//! Local operator actions after checked delivery. Each prepared action pins both
//! tips before touching a branch. A retried command can adopt its exact result.
use crate::{
    conversation_store,
    development::{self, git},
    execution::{read, write},
    project_workflow::{advance_target, primary_branch, ref_head, target_checkout, valid_working_branch},
    session_store::Session,
};
use serde_json::{Value, json};
use std::path::Path;

fn field<'a>(v: &'a Value, key: &str) -> Result<&'a str, String> {
    v[key]
        .as_str()
        .ok_or_else(|| format!("Missing delivery {key}"))
}
pub(crate) fn local_git(root: &Path, args: &[&str]) -> Result<String, String> {
    let mut options = vec![
        "-c",
        "user.name=Waywr",
        "-c",
        "user.email=waywr@localhost",
        "-c",
        "core.hooksPath=/dev/null",
        "-c",
        "commit.gpgSign=false",
        "-c",
        "rebase.updateRefs=false",
        "-c",
        "rebase.autoStash=false",
        "-c",
        "rerere.enabled=false",
    ];
    options.extend_from_slice(args);
    git(root, &options)
}
fn ancestor(root: &Path, a: &str, b: &str) -> bool {
    git(root, &["merge-base", "--is-ancestor", a, b]).is_ok()
}

fn rebase(root: &Path, dir: &Path, source: &str, destination: &str) -> Result<String, String> {
    if ancestor(root, destination, source) {
        return Ok(source.to_owned());
    }
    if ancestor(root, source, destination) {
        return Ok(destination.to_owned());
    }
    // Only this private detached checkout can acquire conflicts. Its creation
    // never checks out or rewrites either of the named branches.
    let scratch = dir.join(crate::execution::random_token()?);
    let path = scratch.to_str().ok_or("Invalid temporary checkout path")?;
    local_git(root, &["worktree", "add", "--detach", path, source])?;
    let result = local_git(
        &scratch,
        &[
            "rebase",
            "--no-autosquash",
            "--no-update-refs",
            "--rebase-merges",
            destination,
        ],
    )
    .and_then(|_| git(&scratch, &["rev-parse", "HEAD"]));
    local_git(root, &["worktree", "remove", "--force", path])?;
    result.map_err(|e| {
        format!("Could not rebase the delivery. Both branches retain their original tips. {e}")
    })
}

fn prepared_result(
    s: &Session,
    p: &Value,
    dir: &Path,
    action: &str,
    source: &str,
    dest: &str,
) -> Result<String, String> {
    match action {
        "merge" => {
            if ancestor(&s.project, source, dest) {
                return Ok(dest.to_owned());
            }
            let tree=local_git(&s.project,&["merge-tree","--write-tree",dest,source])
                .map_err(|e|format!("Git could not merge these commits cleanly. Both branches retain their original tips. {e}"))?;
            let title = field(p, "title")?;
            let body = field(p, "body")?;
            if title.trim().is_empty()
                || title.len() > 512
                || title.chars().any(char::is_control)
                || body.len() > 32768
                || body.contains('\0')
            {
                return Err("Enter a short merge title and a valid body".into());
            }
            let tree = tree.lines().next().ok_or("Missing merged tree")?;
            let mut args = vec!["commit-tree", tree, "-p", dest, "-p", source, "-m", title];
            if !body.trim().is_empty() {
                args.extend(["-m", body]);
            }
            local_git(&s.project, &args)
        }
        "rebase" => rebase(&s.project, dir, source, dest),
        "delete" => Ok(String::new()),
        _ => Err("Unknown local branch action".into()),
    }
}

pub fn command(s: &Session, body: &Value) -> Result<Value, String> {
    if let Some(writer) = &s.workflow.writer {
        let b = body.clone();
        return writer.call(move |s| command(s, &b));
    }
    conversation_store::valid_command(body, "delivery.manage").map_err(|e| e.to_string())?;
    let mut conn = s.workflow.connection()?;
    let tx = conn
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|e| e.to_string())?;
    if let Some(prior) = conversation_store::prior(&tx, body)? {
        return Ok(prior);
    }
    let p = &body["payload"];
    let work_id = field(p, "work_id")?;
    let work = s
        .development_record("workflow", work_id)?
        .ok_or("Delivery not found")?;
    if work["status"] != "delivered"
        || work["delivery"]["kind"] != "checked-local"
        || work["delivery"]["commit"] != p["delivered_commit"]
    {
        return Err("Choose a completed local delivery".into());
    }
    if s.chat_reserved()?.is_some()
        || s.development_records("workflow")?
            .iter()
            .any(|w| !matches!(w["status"].as_str(), Some("delivered" | "cancelled")))
        || s.development_records("unit")?
            .iter()
            .any(|u| u["status"] == "running")
    {
        return Err("Wait for the coordinator and assignments to finish".into());
    }
    let _git =
        crate::execution::FileLock::exclusive(&s.workflow.state.join("development-git.lock"))?;
    let branch = field(&work["delivery"], "target")?;
    let action = field(p, "operation")?;
    let dest = field(p, "destination")?;
    if matches!(action, "merge" | "rebase") {
        crate::project_privacy::confirm_policy(&s.project, &work["policy"]["project_workflow"])?;
    }
    if !valid_working_branch(branch)
        || !valid_working_branch(dest)
        || dest == branch
        || !matches!(action, "merge" | "rebase" | "delete")
    {
        return Err("Choose a different local destination branch".into());
    }
    let original = field(&work["delivery"], "commit")?;
    let previous = s
        .development_record("local_delivery", work_id)?
        .unwrap_or(Value::Null);
    let source = previous["source_head"].as_str().unwrap_or(original);
    let destination = field(p, "destination_head")?;
    if previous["operation"] == "delete" || p["source_head"] != source {
        return Err("This delivery branch changed. Reopen /deliverable.".into());
    }
    if action != "merge"
        && (primary_branch(branch)
            || git(
                &s.project,
                &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"],
            )
            .ok()
            .as_deref()
                == Some(&format!("origin/{branch}")))
    {
        return Err("The primary branch cannot be rebased or deleted here".into());
    }
    let dir = s
        .workflow
        .state
        .join("session/deliverables")
        .join(crate::codec::sha256(field(body, "command_id")?.as_bytes()));
    let plan = dir.join("intent.json");
    let digest = crate::codec::canonical_sha256(body).map_err(|e| e.to_string())?;
    let source_now = ref_head(&s.project, branch).ok();
    let dest_now = ref_head(&s.project, dest)?;
    let result = if plan.exists() {
        let v = read(&plan)?;
        if v["input"] != digest {
            return Err("Delivery action ID has different input".into());
        }
        field(&v, "result")?.to_owned()
    } else {
        if source_now.as_deref() != Some(source) || dest_now != destination {
            return Err("A branch moved. Reopen /deliverable to review the new tips.".into());
        }
        if git(&s.project, &["merge-base", source, destination]).is_err() {
            return Err("These branches have no shared history".into());
        }
        if action == "delete" && !ancestor(&s.project, source, destination) {
            return Err(format!(
                "Merge into {dest} before deleting {branch}, or choose a branch containing the delivery."
            ));
        }
        if matches!(action, "delete" | "rebase") && target_checkout(&s.project, branch)?.is_some() {
            return Err(format!(
                "Switch the checkout using {branch} to another branch before {action}."
            ));
        }
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let result = prepared_result(s, p, &dir, action, source, destination)?;
        write(&plan, &json!({"input":digest,"result":result}), true)?;
        result
    };
    let new_source = if action == "rebase" {
        result.as_str()
    } else {
        source
    };
    // Preserve the exact originally checked commit across all dispositions.
    let archive = format!("refs/waywr/archive/{work_id}/delivered");
    if git(&s.project, &["rev-parse", "--verify", &archive])
        .ok()
        .as_deref()
        != Some(original)
    {
        git(&s.project, &["update-ref", &archive, original, ""])?;
    }
    match action {
        "merge" => {
            if ref_head(&s.project, branch)? != source {
                return Err("Delivery branch advanced; review again".into());
            }
            advance_target(&s.project, dest, destination, &result)?;
        }
        "delete" | "rebase" => {
            if ref_head(&s.project, dest)? != destination {
                return Err("Destination advanced; review again".into());
            }
            let current = ref_head(&s.project, branch).ok();
            if (action == "delete" && current.is_some())
                || (action == "rebase" && current.as_deref() != Some(&result))
            {
                if target_checkout(&s.project, branch)?.is_some() {
                    return Err(format!("Switch off {branch} before {action}."));
                }
                let reference = format!("refs/heads/{branch}");
                if action == "delete" {
                    git(&s.project, &["update-ref", "-d", &reference, source])?;
                } else {
                    git(&s.project, &["update-ref", &reference, &result, source])?;
                }
            }
        }
        _ => unreachable!(),
    }
    let record = json!({"work_id":work_id,"operation":action,"source_head":new_source,"target":branch,
        "destination":dest,"destination_head":destination,"result":result,"delivered_commit":original,
        "title":p["title"],"body":p["body"]});
    development::save(&s.project, &tx, "local_delivery", work_id, &record)?;
    let (seq, _) = conversation_store::event(&tx, "delivery.managed", Some(work_id), &record)?;
    if let Some(request) = work["request_id"].as_str() {
        crate::request_history::tag(&tx, seq, request, "user")?;
    }
    let outcome = json!({"status":"accepted","delivery":record});
    conversation_store::commit(&tx, body, &outcome)?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(outcome)
}
