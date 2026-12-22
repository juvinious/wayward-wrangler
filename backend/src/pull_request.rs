//! Operator-requested draft PRs from completed local deliveries.
use crate::{
    conversation_store,
    deliverable::local_git,
    development::git,
    execution::FileLock,
    project_workflow::{self, valid_working_branch},
    session_store::Session,
};
use serde_json::{Value, json};
use std::{path::Path, process::Command};

type Transport<'a> = dyn Fn(&str, &[&str]) -> Result<String, String> + 'a;

fn field<'a>(v: &'a Value, key: &str) -> Result<&'a str, String> {
    v[key]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("Missing PR {key}"))
}

fn external(project: &Path, program: &str, args: &[&str]) -> Result<String, String> {
    let output = Command::new("timeout")
        .args(["-k", "2", "15", program])
        .args(args)
        .current_dir(project)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GH_PROMPT_DISABLED", "1")
        .env("GH_HOST", "github.com")
        .env_remove("GH_DEBUG")
        .env_remove("GIT_TRACE")
        .env_remove("GIT_CURL_VERBOSE")
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(format!(
            "{program} {} failed ({}). Check the remote, network and GitHub sign-in, then retry.",
            args.first().unwrap_or(&""),
            output.status
        ));
    }
    String::from_utf8(output.stdout)
        .map(|s| s.trim().into())
        .map_err(|e| e.to_string())
}

pub(crate) fn remote_repo(project: &Path, remote: &str, push: bool) -> Result<String, String> {
    if remote.is_empty()
        || !remote
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
        || remote.starts_with('-')
    {
        return Err("Choose a named Git remote in F3 → Project".into());
    }
    let mut args = vec!["remote", "get-url", "--all"];
    if push {
        args.push("--push");
    }
    args.push(remote);
    let url = git(project, &args)?;
    let path = [
        "https://github.com/",
        "ssh://git@github.com/",
        "git@github.com:",
    ]
    .iter()
    .find_map(|prefix| url.strip_prefix(prefix))
    .ok_or("Choose a GitHub remote in F3 → Project")?;
    let repo = path.strip_suffix(".git").unwrap_or(path);
    if repo.split('/').count() != 2
        || !repo.split('/').all(|part| {
            !part.is_empty()
                && part != "."
                && part != ".."
                && part
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
        })
    {
        return Err("Expected one GitHub owner/repository for the remote".into());
    }
    Ok(repo.to_owned())
}

fn digest(v: &Value) -> Result<String, String> {
    crate::codec::canonical_sha256(v).map_err(|e| e.to_string())
}

fn fetch(call: &Transport, project: &Path, remote: &str, branch: &str) -> Result<String, String> {
    let reference = format!("refs/heads/{branch}");
    let scratch = format!("refs/waywr/pr-bases/{}", digest(&json!([remote, branch]))?);
    call(
        "git",
        &[
            "-c",
            "core.hooksPath=/dev/null",
            "fetch",
            "--no-tags",
            "--no-recurse-submodules",
            "--no-write-fetch-head",
            remote,
            &format!("+{reference}:{scratch}"),
        ],
    )?;
    git(
        project,
        &["rev-parse", "--verify", &format!("{scratch}^{{commit}}")],
    )
}

fn save(s: &Session, r: &Value, event: &str) -> Result<(), String> {
    s.development_save("pull_request", field(r, "work_id")?, r, event)
}

/// The target observation can advance during working-branch review, even before delivery.
pub fn delivery_baseline(work: &Value) -> Option<&str> {
    work["policy"]["project_workflow"]["target_commit"]
        .as_str()
        .or(work["base_commit"].as_str())
        .or(work["target_base_commit"].as_str())
}

fn preview(s: &Session, work: &Value, p: &Value, call: &Transport) -> Result<Value, String> {
    let dest = &work["delivery"]["destination"];
    let direct = work["delivery"]["kind"] == "review-pr";
    let storage = if direct { crate::work_repository::root(s,work) } else { s.project.clone() };
    let settings = project_workflow::settings(s)?.unwrap_or_default();
    let remote = field(p, "remote")?;
    let upstream = field(p, "base_remote")?;
    let repo = remote_repo(&s.project, upstream, false)?;
    let head_repo = remote_repo(&s.project, remote, true)?;
    if remote_repo(&s.project, remote, false)? != head_repo {
        return Err("The push and fetch repositories differ on the head remote".into());
    }
    if direct && (dest["remote"] != remote || dest["base_remote"] != upstream
        || dest["base"] != p["base"] || dest["repository"] != repo || dest["head_repository"] != head_repo) {
        return Err("The PR destination differs from the approved repository and remotes.".into());
    }
    if !direct && settings["repository"]
        .as_str()
        .is_some_and(|r| !r.is_empty() && !r.eq_ignore_ascii_case(&repo))
    {
        return Err("Base remote differs from the GitHub repository in project settings".into());
    }
    let base = field(p, "base")?;
    let topic = field(p, "topic")?;
    let title = field(p, "title")?;
    let body = p["body"].as_str().ok_or("Missing PR body")?;
    if !valid_working_branch(topic)
        || !valid_working_branch(base)
        || topic == base
        || topic == work["delivery"]["target"]
        || project_workflow::primary_branch(topic)
        || title.trim().is_empty()
        || title.len() > 512
        || title.chars().any(char::is_control)
        || body.len() > 16000
        || body.contains('\0')
    {
        return Err("Choose a distinct topic branch and valid PR title and body".into());
    }
    let public_text = format!("{topic}\n{title}\n{body}");
    if crate::request_history::redact_text(&public_text) != public_text
        || public_text.contains(s.project.to_string_lossy().as_ref())
        || std::env::var("HOME")
            .ok()
            .filter(|p| p.len() > 1)
            .is_some_and(|p| public_text.contains(&p))
        || public_text.contains("PRIVATE KEY-----")
    {
        return Err("Remove local paths or credential-like text from the PR branch, title and body before publishing.".into());
    }
    let checked = field(&work["delivery"], "commit")?;
    let before = delivery_baseline(work).ok_or("Missing delivery baseline")?;
    let base_tip = fetch(call, &storage, upstream, base)?;
    let prior = s
        .development_records("pull_request")?
        .into_iter()
        .find(|r| {
            !direct && r["checked"] == before
                && r["repository"] == repo
                && r["head_repository"] == head_repo
                && r["topic"] == topic
                && r["base"] == base
                && r["number"].is_u64()
                && matches!(r["phase"].as_str(), Some("failed" | "waiting" | "passed"))
        });
    let listed = if direct {
        let number = dest["number"].as_u64().ok_or("Missing approved PR number")?.to_string();
        let pr = query(call,&["pr","view",&number,"--repo",&repo,"--json",PR_FIELDS])?;
        if pr["number"] != dest["number"] { return Err("GitHub returned another PR".into()); }
        Some(json!([pr]))
    } else if prior.is_none() {
        query(
            call,
            &[
                "pr", "list", "--repo", &repo, "--base", base, "--state", "open", "--limit", "100",
                "--json", PR_FIELDS,
            ],
        )
        .ok()
    } else {
        None
    };
    // Repairs may start on a PR that the operator opened before using Waywr.
    // Match the exact starting SHA and both repositories. The preview is the
    // operator's decision to update that PR; changing the suggested topic opts out.
    let baseline = work["base_commit"].as_str().unwrap_or(before);
    let matches: Vec<_> = listed
        .as_ref()
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|pr| {
            let Some(name) = pr["headRefName"].as_str() else {
                return false;
            };
            pr["state"] == "OPEN"
                && pr["headRefOid"] == baseline
                && pr["number"].is_u64()
                && (direct || p["match_baseline_pr"] == true || name == topic)
                && valid_working_branch(name)
                && !project_workflow::primary_branch(name)
                && name != base
                && name != work["delivery"]["target"]
                && same_pr(
                    &json!({"head_repository":head_repo,"topic":name,"base":base}),
                    pr,
                )
        })
        .collect();
    let existing = match matches.as_slice() {
        [] if direct => return Err("The selected PR is no longer open at the approved starting commit and destination. Refresh its head and review a new repair.".into()),
        [] => None,
        [one] => Some(*one),
        several => Some(*several.iter().find(|pr| pr["headRefName"] == topic).ok_or(
            "Several open PRs share the delivery baseline. Enter the intended topic branch.",
        )?),
    };
    let topic = existing
        .and_then(|pr| pr["headRefName"].as_str())
        .unwrap_or(topic);
    let parent = prior
        .as_ref()
        .and_then(|r| r["head"].as_str())
        .or_else(|| existing.and_then(|pr| pr["headRefOid"].as_str()))
        .unwrap_or(&base_tip);
    let before = if existing.is_some() { baseline } else { before };
    let common = git(&storage, &["merge-base", before, &base_tip])?;
    let include = p["include_earlier"] == true && prior.is_none() && existing.is_none();
    let start = if include { common.as_str() } else { before };
    let tree=local_git(&storage,&["merge-tree","--write-tree",&format!("--merge-base={start}"),parent,checked])
        .map_err(|_|"This delivery conflicts with the destination. Integrate and check the changes on the working branch first.".to_owned())?;
    let tree = tree.lines().next().ok_or("Missing PR tree")?;
    if direct && tree != git(&storage,&["rev-parse",&format!("{checked}^{{tree}}")])? {
        return Err("The PR update must contain the exact checked files.".into());
    }
    let diff_from = git(&storage, &["merge-base", &base_tip, parent])?;
    let changes = git(
        &storage,
        &["diff", "--stat", "--no-ext-diff", &diff_from, tree, "--"],
    )?;
    if changes.is_empty() {
        return Err("The destination already contains these changes".into());
    }
    let commit = local_git(
        &storage,
        &["commit-tree", tree, "-p", parent, "-m", title, "-m", body],
    )?;
    project_workflow::check_delivery_content_in(&s.project, &storage, parent, &commit)?;
    let reference = format!("refs/heads/{topic}");
    let local = git(&storage, &["show-ref", "--verify", "--hash", &reference]).ok();
    let previous = s
        .development_record("pull_request", field(work, "work_id")?)?
        .unwrap_or_default();
    let our_local = previous["topic"] == topic
        && previous["phase"] == "prepared"
        && previous["head"].as_str() == local.as_deref();
    let mut head = commit;
    if let Some(existing) = local.as_deref()
        && existing != parent
        && !our_local
    {
        if git(&storage, &["rev-parse", &format!("{existing}^{{tree}}")])? != tree {
            return Err("The local topic branch has different content. Choose a new topic or the matching repair branch.".into());
        }
        // A tree match alone cannot authorize publication of another local commit message.
        if git(&storage, &["show", "-s", "--format=%P", existing])? != parent {
            return Err("The existing topic has different history. Choose another branch.".into());
        }
        let advertised = call("git", &["ls-remote", "--heads", remote, &reference])?;
        if existing != head && advertised.split_whitespace().next() != Some(existing) {
            return Err(
                "The local topic contains an unpublished commit. Choose a new topic.".into(),
            );
        }
        head = existing.to_owned();
    }
    let earlier = if common != before && prior.is_none() && existing.is_none() {
        git(
            &storage,
            &[
                "log",
                "--first-parent",
                "--format=%h %s",
                &format!("{common}..{before}"),
                "--",
            ],
        )?
    } else {
        String::new()
    };
    if changes.len() + earlier.len() > 96_000 {
        return Err("PR overview is too large. Prepare a smaller delivery.".into());
    }
    let mut r = json!({"work_id":work["work_id"],"request_id":work["request_id"],"checked":checked,
        "phase":"preview","topic":topic,"repository":repo,"head_repository":head_repo,"base":base,"base_head":base_tip,
        "remote":remote,"base_remote":upstream,"title":title,"body":body,"head":head,"parent":parent,"local_before":local,
        "diff_from":diff_from,"changes":changes,"earlier":earlier,"include_earlier":include,"previous_work":prior.as_ref().map(|r|&r["work_id"]),
        "private_git":direct,"baseline_pr":existing.is_some(),"number":prior.as_ref().map(|r|&r["number"]).or_else(||existing.map(|pr|&pr["number"]))});
    r["match_baseline_pr"] = json!(p["match_baseline_pr"] == true);
    if prior.is_none()
        && p["match_baseline_pr"] == true
        && listed.as_ref().is_none_or(|rows| !rows.is_array())
    {
        r["needs_pr_lookup"] = json!(true);
    }
    r["preview_token"] = p["preview_token"].clone();
    r["preview_id"] = json!(digest(&r)?);
    if existing.is_none() {
        if let Some(rows) = &listed {
            let mut matching = Vec::new();
            for pr in rows.as_array().into_iter().flatten() {
                let Some(name) = pr["headRefName"].as_str().filter(|v| {
                    valid_working_branch(v) && *v != base && !project_workflow::primary_branch(v)
                }) else {
                    continue;
                };
                let Some(oid) = pr["headRefOid"]
                    .as_str()
                    .filter(|v| v.len() == 40 && v.bytes().all(|b| b.is_ascii_hexdigit()))
                else {
                    continue;
                };
                let mut candidate = r.clone();
                candidate["topic"] = json!(name);
                if same_pr(&candidate, pr)
                    && git(
                        &storage,
                        &["rev-parse", "--verify", &format!("{oid}^{{tree}}")],
                    )
                    .ok()
                    .as_deref()
                        == Some(tree)
                    && (oid == checked
                        || git(&storage, &["show", "-s", "--format=%P", oid])
                            .ok()
                            .as_deref()
                            == Some(parent))
                {
                    candidate["head"] = json!(oid);
                    apply_status(&mut candidate, pr)?;
                    matching.push(candidate);
                }
            }
            if let Some(exact) = matching.iter().find(|r| r["topic"] == topic) {
                return Ok(exact.clone());
            }
            if matching.len() == 1 {
                return Ok(matching.remove(0));
            }
            if matching.len() > 1 {
                return Err(
                    "Several open PRs contain this delivery. Enter the intended PR branch name."
                        .into(),
                );
            }
        }
    }
    // Keep a preview's exact commit reachable before the operator creates a branch.
    local_git(
        &storage,
        &[
            "update-ref",
            &format!("refs/waywr/pr-previews/{}", digest(&work["work_id"])?),
            &head,
        ],
    )?;
    Ok(r)
}

const PR_FIELDS: &str = "number,url,state,isDraft,headRefOid,headRefName,baseRefName,headRepository,headRepositoryOwner,statusCheckRollup";
fn same_pr(r: &Value, pr: &Value) -> bool {
    let repository = format!(
        "{}/{}",
        pr["headRepositoryOwner"]["login"].as_str().unwrap_or(""),
        pr["headRepository"]["name"].as_str().unwrap_or("")
    );
    repository.eq_ignore_ascii_case(r["head_repository"].as_str().unwrap_or(""))
        && pr["baseRefName"] == r["base"]
        && pr["headRefName"] == r["topic"]
}

fn apply_status(r: &mut Value, pr: &Value) -> Result<(), String> {
    if !same_pr(r, pr) || !pr["number"].is_u64() || (r["number"].is_u64() && r["number"] != pr["number"]) {
        return Err("GitHub returned a different PR identity".into());
    }
    r["number"] = pr["number"].clone();
    r["url"] = json!(format!(
        "https://github.com/{}/pull/{}",
        field(r, "repository")?,
        pr["number"]
    ));
    let checks:Vec<Value>=pr["statusCheckRollup"].as_array().into_iter().flatten().map(|c|{
        let raw=c["conclusion"].as_str().filter(|v|!v.is_empty()).or(c["state"].as_str()).unwrap_or("");
        let state=match raw {"SUCCESS"|"SKIPPED"|"NEUTRAL"=>"passed","FAILURE"|"ERROR"|"TIMED_OUT"|"CANCELLED"|"ACTION_REQUIRED"|"STARTUP_FAILURE"|"STALE"=>"failed",_=>"pending"};
        let name=c["name"].as_str().or(c["context"].as_str()).unwrap_or("Unnamed check");
        let url=c["detailsUrl"].as_str().or(c["targetUrl"].as_str()).filter(|s|s.starts_with("https://")&&s.len()<=2048 && !s.chars().any(char::is_control));
        json!({"name":name.chars().filter(|c|!c.is_control()).take(256).collect::<String>(),"state":state,"url":url})
    }).collect();
    r["phase"] = json!(match pr["state"].as_str() {
        Some("MERGED") => "merged",
        Some("CLOSED") => "closed",
        Some("OPEN") if pr["headRefOid"] != r["head"] => "head-changed",
        Some("OPEN") if checks.iter().any(|c| c["state"] == "failed") => "failed",
        Some("OPEN") if !checks.is_empty() && checks.iter().all(|c| c["state"] == "passed") =>
            "passed",
        Some("OPEN") => "waiting",
        _ => return Err("Unknown GitHub PR state".into()),
    });
    r["draft"] = pr["isDraft"].clone();
    r["observed_head"] = pr["headRefOid"].clone();
    r["checks"] = json!(checks);
    Ok(())
}

/// Compare the local topic with the observed PR head without fetching into the checkout.
fn local_comparison(s: &Session, r: &Value) -> Value {
    let Some(topic) = r["topic"].as_str().filter(|t| valid_working_branch(t)) else {
        return Value::Null;
    };
    let Ok(local) = project_workflow::ref_head(&s.project, topic) else {
        return json!({"exists":false});
    };
    let Some(hosted) = r["observed_head"].as_str().filter(|s| s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit())) else {
        return Value::Null;
    };
    let mut details = json!({"exists":true,"head":local});
    let mut cmd = Command::new("git");
    if r["private_git"] == true {
        let private = crate::work_repository::root(s, r);
        if private.canonicalize().ok().as_ref() != Some(&private) {
            return details;
        }
        // Git accepts a quoted alternate object path, including embedded colons.
        if let Some(path) = private.join("objects").to_str() {
            cmd.env("GIT_ALTERNATE_OBJECT_DIRECTORIES", json!(path).to_string());
        }
    }
    if let Ok(output) = cmd.current_dir(&s.project)
        .args(["rev-list", "--left-right", "--count", &format!("{local}...{hosted}"), "--"])
        .output()
        && output.status.success()
        && let Ok(counts) = std::str::from_utf8(&output.stdout)
        && let Some((ahead, behind)) = counts.trim().split_once('\t')
        && let (Ok(a), Ok(b)) = (ahead.parse::<u64>(), behind.parse::<u64>())
    {
        details["ahead"] = json!(a);
        details["behind"] = json!(b);
    }
    details
}

fn query(call: &Transport, args: &[&str]) -> Result<Value, String> {
    serde_json::from_str(&call("gh", args)?).map_err(|e| e.to_string())
}

fn refresh(r: &mut Value, call: &Transport) -> Result<(), String> {
    let n = r["number"].as_u64().ok_or("Missing PR number")?.to_string();
    let pr = query(
        call,
        &[
            "pr",
            "view",
            &n,
            "--repo",
            field(r, "repository")?,
            "--json",
            PR_FIELDS,
        ],
    )?;
    let old_checks = r["checks"].clone();
    apply_status(r, &pr)?;
    let prefix = format!(
        "https://github.com/{}/actions/runs/",
        field(r, "repository")?
    );
    let repo = field(r, "repository")?.to_owned();
    for check in r["checks"]
        .as_array_mut()
        .into_iter()
        .flatten()
        .filter(|c| c["state"] == "failed")
    {
        let Some(path) = check["url"].as_str().and_then(|s| s.strip_prefix(&prefix)) else {
            continue;
        };
        let Some((run, job)) = path.split_once("/job/") else {
            continue;
        };
        if ![run, job]
            .iter()
            .all(|s| !s.is_empty() && s.len() <= 20 && s.bytes().all(|b| b.is_ascii_digit()))
        {
            continue;
        }
        if let Some(saved) = old_checks
            .as_array()
            .into_iter()
            .flatten()
            .find(|old| old["url"] == check["url"] && old["failed_steps"].is_array())
        {
            check["failed_steps"] = saved["failed_steps"].clone();
            continue;
        }
        let endpoint = format!("repos/{repo}/actions/jobs/{job}");
        if let Ok(detail) = query(call, &["api", &endpoint]) {
            check["failed_steps"] = json!(
                detail["steps"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|step| step["conclusion"] == "failure")
                    .filter_map(|step| step["name"].as_str())
                    .take(12)
                    .map(|name| crate::request_history::redact_text(
                        &name
                            .chars()
                            .filter(|c| !c.is_control())
                            .take(256)
                            .collect::<String>()
                    ))
                    .collect::<Vec<_>>()
            );
        }
    }
    Ok(())
}

fn prepare_local(s: &Session, r: &Value) -> Result<(), String> {
    let topic = field(r, "topic")?;
    let head = field(r, "head")?;
    let reference = format!("refs/heads/{topic}");
    if project_workflow::ref_head(&s.project, topic)
        .ok()
        .as_deref()
        == Some(head)
    {
        return Ok(());
    }
    if project_workflow::target_checkout(&s.project, topic)?.is_some() {
        return Err("Switch off the topic branch before updating it.".into());
    }
    local_git(
        &s.project,
        &[
            "update-ref",
            &reference,
            head,
            r["local_before"].as_str().unwrap_or(""),
        ],
    )?;
    Ok(())
}

fn publish(s: &Session, r: &mut Value, call: &Transport) -> Result<(), String> {
    let frozen = r.clone();
    let topic = field(&frozen, "topic")?;
    let base = field(&frozen, "base")?;
    let repo = field(&frozen, "repository")?;
    let remote = field(&frozen, "remote")?;
    let upstream = field(&frozen, "base_remote")?;
    let head = field(&frozen, "head")?;
    let head_repo = field(&frozen, "head_repository")?;
    if remote_repo(&s.project, remote, true)? != head_repo
        || remote_repo(&s.project, upstream, false)? != repo
    {
        return Err("Remote repository changed since preview".into());
    }
    let list = query(
        call,
        &[
            "pr", "list", "--repo", repo, "--head", topic, "--base", base, "--state", "all",
            "--json", PR_FIELDS,
        ],
    )?;
    let prs: Vec<_> = list
        .as_array()
        .ok_or("Invalid PR list")?
        .iter()
        .filter(|pr| same_pr(r, pr))
        .collect();
    let prior = r["previous_work"].is_string() || r["baseline_pr"] == true;
    let matches_head =
        |pr: &&Value| pr["headRefOid"] == head && (!prior || pr["number"] == r["number"]);
    if let Some(pr) = prs
        .iter()
        .copied()
        .filter(matches_head)
        .find(|pr| pr["state"] == "OPEN")
        .or_else(|| prs.iter().copied().find(matches_head))
    {
        apply_status(r, pr)?;
        return Ok(());
    }
    if let Some(existing) = prs.iter().find(|pr| pr["state"] == "OPEN")
        && !(prior && existing["number"] == r["number"] && existing["headRefOid"] == r["parent"])
    {
        return Err("An open PR already uses this branch at a different commit.".into());
    }
    if prior
        && !prs
            .iter()
            .any(|pr| pr["number"] == r["number"] && pr["state"] == "OPEN")
    {
        return Err("The original PR is no longer open".into());
    }
    let observed_base = call(
        "git",
        &[
            "ls-remote",
            "--heads",
            upstream,
            &format!("refs/heads/{base}"),
        ],
    )?;

    let reference = format!("refs/heads/{topic}");
    let observed = call("git", &["ls-remote", "--heads", remote, &reference])?;
    let old = observed.split_whitespace().next().unwrap_or("");
    if old != head && observed_base.split_whitespace().next() != r["base_head"].as_str() {
        r["phase"] = json!("prepared");
        save(s, r, "delivery.pr_status")?;
        return Err("The PR base advanced. Preview the delivery again.".into());
    }
    if old != head {
        let expected = if prior { field(&frozen, "parent")? } else { "" };
        if old != expected {
            r["phase"] = json!("prepared");
            save(s, r, "delivery.pr_status")?;
            return Err("Remote topic changed. Publication stopped before pushing.".into());
        }
        r["phase"] = json!("publishing");
        save(s, r, "delivery.pr_publishing")?;
        // The update is always a new branch or a child of the previously published head.
        call(
            "git",
            &[
                "-c",
                "core.hooksPath=/dev/null",
                "push",
                "--no-follow-tags",
                &format!("--force-with-lease={reference}:{expected}"),
                remote,
                &format!("{head}:{reference}"),
            ],
        )?;
    }
    if !prior {
        r["phase"] = json!("publishing");
        save(s, r, "delivery.pr_publishing")?;
        let branch = if repo.eq_ignore_ascii_case(head_repo) {
            topic.to_owned()
        } else {
            format!("{}:{topic}", head_repo.split('/').next().unwrap_or(""))
        };
        call(
            "gh",
            &[
                "pr",
                "create",
                "--draft",
                "--repo",
                repo,
                "--base",
                base,
                "--head",
                &branch,
                "--title",
                field(r, "title")?,
                "--body",
                r["body"].as_str().unwrap_or(""),
            ],
        )?;
    }
    let list = query(
        call,
        &[
            "pr", "list", "--repo", repo, "--head", topic, "--base", base, "--state", "all",
            "--json", PR_FIELDS,
        ],
    )?;
    let pr = list
        .as_array()
        .and_then(|rows| {
            rows.iter().find(|pr| {
                same_pr(r, pr)
                    && pr["headRefOid"] == head
                    && pr["state"] == "OPEN"
                    && (!prior || pr["number"] == r["number"])
            })
        })
        .ok_or("Waiting for GitHub to show the pushed head. Retry to reconcile the PR.")?;
    apply_status(r, pr)
}

pub(crate) fn apply(s: &Session, p: &Value, call: &Transport) -> Result<Value, String> {
    let key = field(p, "work_id")?;
    let work = s
        .development_record("workflow", key)?
        .ok_or("Missing delivery")?;
    if work["status"] != "delivered"
        || !matches!(work["delivery"]["kind"].as_str(),Some("checked-local" | "review-pr"))
        || !p["checked"].is_string()
        || p["checked"] != work["delivery"]["commit"]
    {
        return Err("Choose the exact completed local delivery".into());
    }
    let previous = s
        .development_record("pull_request", key)?
        .unwrap_or_default();
    let op = field(p, "operation")?;
    if matches!(op, "prepare" | "publish" | "ready") {
        crate::project_privacy::confirm_policy(&s.project, &work["policy"]["project_workflow"])?;
    }
    let direct = work["delivery"]["kind"] == "review-pr";
    let directory = crate::work_repository::root(s, &work);
    let private_call = |program: &str, args: &[&str]| {
        if program != "git" || !direct { return call(program, args); }
        let dest = &work["delivery"]["destination"];
        if directory.canonicalize().map_err(|e|e.to_string())? != directory {
            return Err("Private Git directory moved".into());
        }
        let path = directory.to_str().ok_or("Unsupported Git directory")?;
        let mut options = vec!["-C".to_owned(),path.to_owned(),"--git-dir".to_owned(),path.to_owned()];
        for (key,expected,push) in [("remote","head_repository",true),("base_remote","repository",false)] {
            let name = field(dest,key)?;
            if remote_repo(&s.project,name,push)? != dest[expected] {
                return Err("Configured remote changed since approval".into());
            }
            let url = git(&s.project,&["remote","get-url",name])?;
            options.extend(["-c".into(),format!("remote.{name}.url={url}")]);
            if push {
                let url = git(&s.project,&["remote","get-url","--push",name])?;
                options.extend(["-c".into(),format!("remote.{name}.pushurl={url}")]);
            }
            if dest["base_remote"] == dest["remote"] { break; }
        }
        let mut command: Vec<_> = options.iter().map(String::as_str).collect();
        command.extend_from_slice(args);
        call(program,&command)
    };
    let call: &Transport = &private_call;
    let mut r = previous.clone();
    if op == "preview"
        && p["preview_token"].is_string()
        && previous["preview_token"] == p["preview_token"]
    {
        return Ok(json!({"status":"accepted","phase":previous["phase"]}));
    }
    if op == "refresh" {
        if !previous["observed_head"].is_string() {
            return Err("Publish or update the previewed PR before refreshing its checks".into());
        }
        refresh(&mut r, call)?;
    } else if matches!(op, "sync" | "ready") {
        if !p["preview_id"].is_string() || p["preview_id"] != previous["preview_id"]
            || !previous["observed_head"].is_string() || p["observed_head"] != previous["head"]
            || previous["observed_head"] != p["observed_head"] {
            return Err("Review the published PR and its current head first.".into());
        }
        refresh(&mut r, call)?;
        if !matches!(r["phase"].as_str(), Some("waiting" | "failed" | "passed")) {
            return Err("The PR changed. Refresh before continuing.".into());
        }
        let topic = field(&r, "topic")?;
        if op == "ready" {
            if r["draft"] == true {
                call("gh", &["pr", "ready", &r["number"].to_string(), "--repo", field(&r, "repository")?])?;
                refresh(&mut r, call)?;
            }
            if r["draft"] != false {
                return Err("GitHub has not confirmed the PR is ready. Refresh to check.".into());
            }
        } else {
            let local = local_comparison(s, &r);
            let tip = field(&r, "head")?;
            if !valid_working_branch(topic) || project_workflow::primary_branch(topic) || r["base"] == topic {
                return Err("Choose a PR topic branch for a fast-forward.".into());
            }
            if local["head"] != tip {
                if !p["local_head"].is_string() || p["local_head"] != local["head"]
                    || local["ahead"] != 0 || local["behind"].as_u64().unwrap_or(0) == 0 {
                    return Err("Local branch changed or has its own commits. Refresh to compare both tips.".into());
                }
                if project_workflow::target_checkout(&s.project, topic)?.is_some_and(|path| path != s.project) {
                    return Err("This topic is checked out in another worktree. Update it there.".into());
                }
                crate::work_repository::transfer(&crate::work_repository::root(s, &r), &s.project, tip)?;
                project_workflow::advance_target(&s.project, topic, field(&local, "head")?, tip)?;
            }
        }
    } else if op == "preview" {
        if previous["observed_head"].is_string() || previous["phase"] == "publishing" {
            return Err("This delivery already has a publication. Open its PR status.".into());
        }
        r = preview(s, &work, p, call)?;
    } else {
        if !p["preview_id"].is_string() || p["preview_id"] != r["preview_id"] {
            return Err("Preview changed. Review the current PR card.".into());
        }
        if !matches!(
            r["phase"].as_str(),
            Some("preview" | "prepared" | "publishing")
        ) {
            if op == "publish" && r["number"].is_u64() && r["observed_head"] == r["head"] {
                return Ok(json!({"status":"accepted","phase":r["phase"]}));
            }
            return Err("This delivery already has a PR".into());
        }
        if !matches!(op, "prepare" | "publish") {
            return Err("Unknown PR action".into());
        }
        if r["phase"] == "publishing" && op == "prepare" {
            return Err("Resume the pending publication.".into());
        }
        if op == "publish" && r["needs_pr_lookup"] == true {
            return Err("GitHub PR lookup was unavailable. Please preview again before publishing.".into());
        }
        if direct && (op == "prepare" || r["number"] != work["delivery"]["destination"]["number"] || r["baseline_pr"] != true) {
            return Err("This delivery can only update the selected existing PR.".into());
        }
        if op == "prepare" || r["baseline_pr"] != true {
            prepare_local(s, &r)?;
        }
        r["phase"] = json!("prepared");
        if op == "publish" {
            if previous["phase"] != "publishing" {
                save(s, &r, "delivery.pr_status")?;
            }
            publish(s, &mut r, call)?;
        }
    }
    if r["observed_head"].is_string() {
        r["local_branch"] = local_comparison(s, &r);
        r.as_object_mut().unwrap().remove("refresh_error");
    }
    save(
        s,
        &r,
        if r["phase"] == "failed" && previous["phase"] != "failed" {
            "delivery.pr_failed"
        } else if r["phase"] == "passed" && previous["phase"] != "passed" {
            "delivery.pr_passed"
        } else {
            "delivery.pr_status"
        },
    )?;
    Ok(json!({"status":"accepted","phase":r["phase"]}))
}

fn diff_page(s: &Session, p: &Value) -> Result<Value, String> {
    use std::io::{self, Read};
    use std::process::Stdio;
    let r = s
        .development_record("pull_request", field(p, "work_id")?)?
        .ok_or("Preview this PR first")?;
    if !p["preview_id"].is_string() || p["preview_id"] != r["preview_id"] {
        return Err("The PR preview changed".into());
    }
    let offset = p["offset"].as_u64().ok_or("Missing diff offset")?;
    const PAGE: u64 = 12 * 1024;
    let mut child = Command::new("git")
        .current_dir(crate::work_repository::root(s,&r))
        .args([
            "diff",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            field(&r, "diff_from")?,
            field(&r, "head")?,
            "--",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let read_page = (|| -> io::Result<Vec<u8>> {
        let mut stream = child.stdout.take().unwrap();
        io::copy(&mut stream.by_ref().take(offset), &mut io::sink())?;
        let mut bytes = Vec::new();
        stream.take(PAGE + 1).read_to_end(&mut bytes)?;
        Ok(bytes)
    })();
    let status = child.wait().map_err(|e| e.to_string())?;
    let mut bytes = read_page.map_err(|e| e.to_string())?;
    let more = bytes.len() > PAGE as usize;
    if !more && !status.success() {
        return Err("Could not read the prepared diff".into());
    }
    bytes.truncate(PAGE as usize);
    Ok(
        json!({"status":"accepted","pr_diff":{"work_id":p["work_id"],"preview_id":p["preview_id"],"offset":offset,"next":offset+bytes.len() as u64,
        "more":more,"text":String::from_utf8_lossy(&bytes)}}),
    )
}

pub fn command(s: &Session, body: &Value) -> Result<Value, String> {
    conversation_store::valid_command(body, "delivery.pr").map_err(|e| e.to_string())?;
    if body["payload"]["operation"] == "diff" {
        return diff_page(s, &body["payload"]);
    }
    if let Some(writer) = &s.workflow.writer {
        let body = body.clone();
        return writer.call(move |session| command(session, &body));
    }
    let p = &body["payload"];
    let key = field(p, "work_id")?;
    let mut c = s.workflow.connection()?;
    let tx = c
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|e| e.to_string())?;
    if let Some(out) = conversation_store::prior(&tx, body)? {
        return Ok(out);
    }
    let old = crate::development::row(&s.project, &tx, "pull_request_job", key)?;
    if old.as_ref().is_some_and(|j| j["status"] == "queued") {
        return Err("The PR action is already queued".into());
    }
    let work =
        crate::development::row(&s.project, &tx, "workflow", key)?.ok_or("Missing delivery")?;
    if work["status"] != "delivered"
        || work["delivery"]["commit"] != p["checked"]
        || !matches!(
            p["operation"].as_str(),
            Some("preview" | "prepare" | "publish" | "refresh" | "sync" | "ready")
        )
    {
        return Err("Choose a completed delivery and a listed PR action".into());
    }
    let job = json!({"work_id":key,"command_id":body["command_id"],"payload":p,"status":"queued"});
    crate::development::save(&s.project, &tx, "pull_request_job", key, &job)?;
    let out = json!({"status":"accepted","phase":"queued"});
    conversation_store::commit(&tx, body, &out)?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(out)
}

pub fn process_jobs(s: &Session, still_here: &dyn Fn() -> bool) -> Result<(), String> {
    process_jobs_using(s, still_here, &|program, args| {
        external(&s.project, program, args)
    })
}
fn process_jobs_using(
    s: &Session,
    still_here: &dyn Fn() -> bool,
    transport: &Transport,
) -> Result<(), String> {
    for mut job in s.development_records("pull_request_job")? {
        if job["status"] != "queued" || !still_here() {
            continue;
        }
        let Some(_lock) = FileLock::try_exclusive(&s.workflow.state.join("pull-request.lock"))?
        else {
            return Ok(());
        };
        let key = field(&job, "work_id")?.to_owned();
        let call = |program: &str, args: &[&str]| {
            if !still_here() {
                return Err("Project location or service changed".into());
            }
            transport(program, args)
        };
        let result = apply(s, &job["payload"], &call);
        if !still_here() {
            return Ok(());
        }
        job["status"] = json!(if result.is_ok() { "done" } else { "error" });
        job["error"] = json!(result.err());
        // UI reads the outcome and the durable preview; no reason to retain a second PR body.
        job.as_object_mut().unwrap().remove("payload");
        s.development_save("pull_request_job", &key, &job, "delivery.pr_action")?;
    }
    Ok(())
}

pub fn poll(s: &Session, still_here: &dyn Fn() -> bool) -> Result<(), String> {
    let rows = s.development_records("pull_request")?;
    for row in &rows {
        if !matches!(
            row["phase"].as_str(),
            Some("failed" | "waiting" | "passed" | "head-changed")
        ) || !still_here()
        {
            continue;
        }
        let Some(_lock) = FileLock::try_exclusive(&s.workflow.state.join("pull-request.lock"))?
        else {
            return Ok(());
        };
        let id = field(row, "work_id")?;
        if rows.iter().any(|r| {
            r["previous_work"] == id
                && r["number"] == row["number"]
                && r["observed_head"].is_string()
        }) {
            continue;
        }
        if s.development_record("pull_request", id)?.as_ref() != Some(row) {
            continue;
        }
        let mut next = row.clone();
        if let Err(error) = refresh(&mut next, &|program, args| {
            external(&s.project, program, args)
        }) {
            next["refresh_error"] = json!(error);
        } else {
            next["local_branch"] = local_comparison(s, &next);
            next.as_object_mut().unwrap().remove("refresh_error");
        }
        if still_here() && &next != row {
            let event = if next["phase"] != row["phase"] {
                match next["phase"].as_str() {
                    Some("failed") => "delivery.pr_failed",
                    Some("passed") => "delivery.pr_passed",
                    _ => "delivery.pr_status",
                }
            } else {
                "delivery.pr_status"
            };
            save(s, &next, event)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        cell::{Cell, RefCell},
        fs,
    };

    #[test]
    fn ordinary_delivery_squash_reconciles_lost_pr_create_and_updates_failed_pr() {
        let (_project, s) = crate::provider_selection::recovery_tests::fixture();
        s.development_schema().unwrap();
        let bare = tempfile::tempdir().unwrap();
        git(bare.path(), &["init", "--bare", "-b", "main"]).unwrap();
        let root = &s.project;
        git(root, &["init", "-b", "main"]).unwrap();
        let commit = |name: &str| {
            fs::write(root.join(name), name).unwrap();
            git(root, &["add", "--", name]).unwrap();
            local_git(root, &["commit", "-m", name]).unwrap();
            git(root, &["rev-parse", "HEAD"]).unwrap()
        };
        let base = commit("base.txt");
        git(root, &["push", bare.path().to_str().unwrap(), "HEAD:main"]).unwrap();
        git(
            root,
            &[
                "remote",
                "add",
                "upstream",
                "https://github.com/team/app.git",
            ],
        )
        .unwrap();
        git(
            root,
            &[
                "remote",
                "add",
                "fork",
                "https://github.com/my-fork/app.git",
            ],
        )
        .unwrap();
        git(root, &["switch", "-c", "waywr-work"]).unwrap();
        let before = commit("previous.txt");
        let checked = commit("feature.txt");
        let work = |id: &str, baseline: &str, tip: &str| {
            // Reviewing on the working branch advances its tip before final delivery.
            let w = json!({"work_id":id,"status":"delivered","base_commit":baseline,"target_base_commit":tip,
                "delivery":{"kind":"checked-local","target":"waywr-work","commit":tip}});
            s.development_save("workflow", id, &w, "fixture").unwrap();
        };
        work("one", &before, &checked);
        let pr = RefCell::new(Value::Null);
        let creates = Cell::new(0);
        let pushes = Cell::new(0);
        let offline = Cell::new(false);
        let topic = "feat/contribution";
        let local_url = bare.path().to_str().unwrap();
        let call = |prog: &str, args: &[&str]| -> Result<String, String> {
            if prog == "git" {
                if args.contains(&"push") {
                    pushes.set(pushes.get() + 1);
                }
                let mut a = vec!["-c", "protocol.file.allow=always"];
                a.extend(args.iter().map(|&p| {
                    if matches!(p, "upstream" | "fork") {
                        local_url
                    } else {
                        p
                    }
                }));
                let result = git(root, &a)?;
                if args.contains(&"push") && !pr.borrow().is_null() {
                    pr.borrow_mut()["headRefOid"] = json!(git(bare.path(), &["rev-parse", topic])?);
                }
                return Ok(result);
            }
            assert_eq!(prog, "gh");
            if args == ["api", "repos/team/app/actions/jobs/456"] {
                return Ok(
                    json!({"steps":[{"name":"Run unit tests","conclusion":"failure"}]}).to_string(),
                );
            }
            assert!(args.contains(&"team/app"));
            match args[1] {
                "list" if offline.get() => Err("GitHub unavailable".into()),
                "list" => Ok(if pr.borrow().is_null() {
                    json!([])
                } else {
                    json!([*pr.borrow()])
                }
                .to_string()),
                "create" => {
                    assert!(
                        args.contains(&"--draft") && args.contains(&"my-fork:feat/contribution")
                    );
                    creates.set(creates.get() + 1);
                    *pr.borrow_mut() = json!({"number":42,"headRepository":{"name":"app"},"headRepositoryOwner":{"login":"my-fork"},
                        "state":"OPEN","headRefName":topic,"baseRefName":"main","headRefOid":git(bare.path(),&["rev-parse",topic])?,
                        "statusCheckRollup":[{"name":"tests","status":"IN_PROGRESS"}]});
                    Err("simulated lost response after creation".into())
                }
                "view" => Ok(pr.borrow().to_string()),
                _ => panic!("Unexpected GitHub operation {args:?}"),
            }
        };
        let counter = Cell::new(0);
        let submit = |payload: &Value| -> Result<(), String> {
            let seq = counter.get() + 1;
            counter.set(seq);
            let body = json!({"command_id":format!("test-pr-{seq}"),"action":"delivery.pr","payload":payload});
            let ack = command(&s, &body)?;
            assert_eq!(ack["phase"], "queued");
            assert_eq!(ack, command(&s, &body)?);
            process_jobs_using(&s, &|| true, &call)?;
            let job = s
                .development_record("pull_request_job", field(payload, "work_id")?)?
                .unwrap();
            if let Some(error) = job["error"].as_str() {
                return Err(error.to_owned());
            }
            assert_eq!(job["status"], "done");
            Ok(())
        };
        let mut p = json!({"work_id":"one","checked":checked,"operation":"preview","remote":"fork","base_remote":"upstream","base":"main","topic":topic,
            "title":"Contribute feature","body":"Add feature.txt","include_earlier":false});
        submit(&p).unwrap();
        let record = |id: &str| s.development_record("pull_request", id).unwrap().unwrap();
        let preview = record("one");
        assert!(preview["changes"].as_str().unwrap().contains("feature.txt"));
        assert!(
            !preview["changes"]
                .as_str()
                .unwrap()
                .contains("previous.txt")
        );
        assert!(
            preview["earlier"]
                .as_str()
                .unwrap()
                .contains("previous.txt")
        );
        assert!(project_workflow::ref_head(root, topic).is_err());
        let diff=command(&s,&json!({"command_id":"read-pr-diff","action":"delivery.pr","payload":{"operation":"diff","preview_id":preview["preview_id"],"work_id":"one","offset":0}})).unwrap();
        assert!(
            diff["pr_diff"]["text"]
                .as_str()
                .unwrap()
                .contains("+feature.txt")
        );
        assert!(
            !diff["pr_diff"]["text"]
                .as_str()
                .unwrap()
                .contains("previous.txt")
        );
        p["include_earlier"] = json!(true);
        submit(&p).unwrap();
        assert!(
            record("one")["changes"]
                .as_str()
                .unwrap()
                .contains("previous.txt")
        );
        p["include_earlier"] = json!(false);
        submit(&p).unwrap();
        let preview = record("one");
        p["preview_id"] = preview["preview_id"].clone();
        p["operation"] = json!("prepare");
        submit(&p).unwrap();
        assert_eq!(pushes.get(), 0);
        p["operation"] = json!("publish");
        assert!(submit(&p).unwrap_err().contains("simulated lost"));
        submit(&p).unwrap();
        assert_eq!(record("one")["phase"], "waiting");
        pr.borrow_mut()["statusCheckRollup"] = json!([{"name":"Linux tests","conclusion":"FAILURE","detailsUrl":"https://github.com/team/app/actions/runs/123/job/456"}]);
        p["operation"] = json!("refresh");
        submit(&p).unwrap();
        assert_eq!(record("one")["checks"][0]["state"], "failed");
        assert_eq!(
            record("one")["checks"][0]["failed_steps"][0],
            "Run unit tests"
        );

        let fixed = commit("repair.txt");
        work("repair", &checked, &fixed);
        p["operation"] = json!("preview");
        p["work_id"] = json!("repair");
        p["checked"] = json!(fixed);
        submit(&p).unwrap();
        let update = record("repair");
        assert_eq!(update["parent"], preview["head"]);
        assert_eq!(update["previous_work"], "one");
        p["operation"] = json!("publish");
        p["preview_id"] = update["preview_id"].clone();
        submit(&p).unwrap();
        assert_eq!(creates.get(), 1);
        assert_eq!(pushes.get(), 2);
        assert_eq!(pr.borrow()["headRefOid"], update["head"]);
        assert_eq!(record("repair")["number"], 42);
        // A repair started on a PR created outside Waywr. Its checked-out topic
        // may contain operator changes; publishing needs only the exact remote ref.
        let external = update["head"].as_str().unwrap();
        git(root, &["switch", topic]).unwrap();
        fs::write(root.join("local-notes"), "keep").unwrap();
        let manual_local_head = git(root, &["rev-parse", "HEAD"]).unwrap();
        let repair = local_git(
            root,
            &[
                "commit-tree",
                &format!("{checked}^{{tree}}"),
                "-p",
                external,
                "-m",
                "Another repair",
            ],
        )
        .unwrap();
        work("external", external, &repair);
        p["work_id"] = json!("external");
        p["checked"] = json!(repair);
        p["operation"] = json!("preview");
        p["topic"] = json!("feat/suggested-new-name");
        p["match_baseline_pr"] = json!(true);
        offline.set(true);
        submit(&p).unwrap();
        p["preview_id"] = record("external")["preview_id"].clone();
        p["operation"] = json!("publish");
        offline.set(false);
        assert!(submit(&p).unwrap_err().contains("preview again"));
        assert_eq!(pushes.get(), 2);
        p["operation"] = json!("preview");
        submit(&p).unwrap();
        let matched = record("external");
        assert_eq!(
            matched["number"], 42,
            "Preview should identify the existing PR at the repair baseline"
        );
        assert_eq!(matched["parent"], external);
        assert_eq!(matched["topic"], topic);
        p["operation"] = json!("publish");
        p["preview_id"] = matched["preview_id"].clone();
        submit(&p).unwrap();
        assert_eq!(creates.get(), 1);
        assert_eq!(pr.borrow()["headRefOid"], matched["head"]);
        assert_eq!(
            git(root, &["rev-parse", "HEAD"]).unwrap(),
            manual_local_head
        );
        assert_eq!(
            fs::read_to_string(root.join("local-notes")).unwrap(),
            "keep"
        );
        assert_eq!(git(bare.path(), &["rev-parse", "main"]).unwrap(), base);
    }
}
