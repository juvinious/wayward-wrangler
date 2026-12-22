//! Ordinary project setup. Saved preferences become authority only in an exact
//! scope/policy approval. Legacy projects keep their existing policy unchanged.
use crate::{
    codec::canonical_sha256,
    development::git,
    execution::{read, write, write_bytes},
    session_store::Session,
};
use rusqlite::OptionalExtension;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
};
fn hash(v: &Value) -> Result<String, String> {
    canonical_sha256(v).map_err(|e| e.to_string())
}
fn text<'a>(v: &'a Value, k: &str) -> Result<&'a str, String> {
    v[k].as_str().ok_or_else(|| format!("Missing setup {k}"))
}
pub fn canonical_project(path: &Path) -> Result<PathBuf, String> {
    let path = path.canonicalize().map_err(|e| e.to_string())?;
    for p in path.ancestors() {
        if p.join(".waywr/project.toml").is_file() {
            return Ok(p.to_path_buf());
        }
    }
    if let Ok(common) = git(
        &path,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    ) {
        let common = PathBuf::from(common);
        if common.file_name().is_some_and(|n| n == ".git") {
            let root = common.parent().ok_or("Git common root missing")?;
            if root.join(".waywr/project.toml").is_file() {
                return Ok(root.to_path_buf());
            }
        }
    }
    Ok(git(&path, &["rev-parse", "--show-toplevel"])
        .ok()
        .map(PathBuf::from)
        .unwrap_or(path))
}
pub fn exclude_state(project: &Path) -> Result<(), String> {
    let Ok(path) = git(
        project,
        &[
            "rev-parse",
            "--path-format=absolute",
            "--git-path",
            "info/exclude",
        ],
    ) else {
        return Ok(());
    };
    let path = PathBuf::from(path);
    let mut value = fs::read_to_string(&path).unwrap_or_default();
    for line in [".waywr/", ".waywr-migration*"] {
        if !value.lines().any(|v| v == line) {
            if !value.is_empty() && !value.ends_with('\n') {
                value.push('\n')
            }
            value.push_str(line);
            value.push('\n');
        }
    }
    write_bytes(&path, value.as_bytes(), false)
}
pub(crate) fn origin_default(project: &Path) -> Option<String> {
    git(project, &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"])
        .ok()?.strip_prefix("origin/").map(str::to_owned)
}

pub fn suggested_merge_target<'a>(observed: &'a Value, working: &str) -> &'a str {
    observed["default_branch"].as_str()
        .or_else(|| ["main", "master"].into_iter().find(|b| observed["branches"][*b].is_string()))
        .or_else(|| observed["branch"].as_str().filter(|b| *b != working && valid_working_branch(b)))
        .unwrap_or("main")
}

pub fn review_before_local_delivery(settings: &Value, default_branch: Option<&str>) -> bool {
    settings["completion"] == "checked-local" && settings["target"].as_str().is_some_and(|working|
        primary_branch(working) || Some(working) == settings["merge_target"].as_str() || Some(working) == default_branch)
}

pub fn detect(project: &Path) -> Value {
    let head = git(project, &["rev-parse", "--verify", "HEAD^{commit}"]).ok();
    let branch = git(project, &["branch", "--show-current"])
        .ok()
        .filter(|v| !v.is_empty());
    let upstream = git(project, &["rev-parse", "--abbrev-ref", "@{upstream}"]).ok();
    let default = origin_default(project);
    let branches = git(project,&["for-each-ref","--format=%(refname:strip=2) %(objectname)","refs/heads/"]).unwrap_or_default();
    let branches: BTreeMap<_,_> = branches.lines().filter_map(|line| line.split_once(' ')).filter(|(name,_)| !name.starts_with("waywr/")).collect();
    json!({"head":head,"branch":branch,"recommended_target":DEFAULT_WORK_BRANCH,"default_branch":default,
        "branches":branches,"upstream":upstream,
        "git_common_directory":git(project,&["rev-parse","--path-format=absolute","--git-common-dir"]).ok(),
        "remotes":git(project,&["remote"]).ok(),"worktrees":git(project,&["worktree","list","--porcelain"]).ok(),
        "dirty":git(project,&["status","--porcelain=v1","--untracked-files=all"]).ok(),
        "input":"Committed baseline excludes uncommitted edits; the primary checkout is never stashed/reset."})
}
pub const DEFAULT_WORK_BRANCH: &str = "waywr-work";
pub fn primary_branch(name: &str) -> bool { matches!(name, "main" | "master") }

pub fn initialize(project: &Path) -> Result<(), String> {
    initialize_with(project, DEFAULT_WORK_BRANCH, "HEAD", "committed")
}

pub fn initialize_with(project: &Path, working: &str, start: &str, baseline_input: &str) -> Result<(), String> {
    initialize_with_target(project, working, start, baseline_input, None)
}

pub fn initialize_with_target(project: &Path, working: &str, start: &str, baseline_input: &str, merge_target: Option<&str>) -> Result<(), String> {
    let path = project.join(".waywr/workflow.json");
    if path.exists() {
        return Ok(());
    }
    let detected = detect(project);
    let settings = json!({"version":1,"baseline":start,"continue_on_target":true,"baseline_input":baseline_input,"target":working,"merge_target":merge_target.unwrap_or_else(||suggested_merge_target(&detected, working)),"completion":"checked-local","human_validation":false,"retention":"retire-clean-owned","remote":null,"repository":null,"merge_method":"squash","generated_outputs":[],"command_recipes":detected["head"].as_str().map(|h|crate::project_knowledge::recipes(project,h)).unwrap_or_default(),"revision":1});
    validate(&settings)?;
    write(&path, &settings, true)?;
    exclude_state(project)
}
/// Seed an empty repository without importing any user files. An existing,
/// unversioned project receives its first commit through the reviewed manifest.
pub fn initialize_git(project: &Path, working: &str, start: &str) -> Result<&'static str, String> {
    if !valid_working_branch(working) { return Err("Invalid working branch".into()); }
    if git(project,&["rev-parse","--git-dir"]).is_err() {
        git(project,&["init","-b","main"])?;
    }
    exclude_state(project)?;
    if ref_head(project,working).is_ok() { return Ok("committed"); }
    let base = if git(project,&["rev-parse","--verify","HEAD"]).is_ok() {
        git(project,&["rev-parse","--verify","--end-of-options",&format!("{start}^{{commit}}")])?
    } else {
        if start != "HEAD" { return Err("A new repository starts at HEAD".into()); }
        if !input_files(project)?.is_empty() || !git(project,&["ls-files"])?.is_empty() {
            return Ok("initialize-files");
        }
        git(project,&["-c","core.hooksPath=/dev/null","-c","user.name=Waywr","-c","user.email=waywr@localhost",
            "-c","commit.gpgsign=false","commit","--allow-empty","-m","Initialize project"])?;
        git(project,&["rev-parse","HEAD"])?
    };
    if ref_head(project,working).is_err() { git(project,&["update-ref",&format!("refs/heads/{working}"),&base,""])?; }
    Ok("committed")
}
pub fn settings(s: &Session) -> Result<Option<Value>, String> {
    let path = s.project.join(".waywr/workflow.json");
    if !path.exists() {
        return Ok(None);
    }
    let v = read(&path)?;
    validate(&v)?;
    Ok(Some(v))
}
pub fn validate(v: &Value) -> Result<(), String> {
    if v["version"] != 1
        || !matches!(
            v["baseline_input"].as_str(),
            Some("committed" | "initialize-files")
        )
        || !matches!(
            v["completion"].as_str(),
            Some("checked-local" | "review-pr" | "github-pr")
        )
        || !v["human_validation"].is_boolean()
        || !matches!(
            v["retention"].as_str(),
            Some("retire-clean-owned" | "retain")
        )
        || v["baseline"]
            .as_str()
            .is_none_or(|s| s.is_empty() || s.starts_with('-') || s.contains('\0'))
    {
        return Err("Invalid project setup; choose baseline input, target, completion and validation explicitly in F3 → Project".into());
    }
    if !v["merge_target"].is_null() && !v["merge_target"].as_str().is_some_and(valid_working_branch) {
        return Err("Choose a valid local target branch for promotion".into());
    }
    if let Some(target) = v["target"].as_str() {
        if !valid_working_branch(target) {
            return Err("Invalid or reserved working branch".into());
        }
    }
    if v["completion"] == "review-pr" && (v["pr_number"].as_str().and_then(|n| n.parse::<u64>().ok()).is_none_or(|n| n == 0)
        || v["baseline_input"] != "committed" || v["remote"].as_str().is_none_or(str::is_empty)
        || v["repository"].as_str().is_none_or(str::is_empty)
        || !v["merge_target"].as_str().is_some_and(valid_working_branch)) {
        return Err("For an existing PR choose its number, repository, push remote, base branch and committed starting revision.".into());
    }
    if v["completion"] == "github-pr" {
        if !matches!(
            v["merge_method"].as_str(),
            Some("merge" | "squash" | "rebase")
        ) || v["remote"]
            .as_str()
            .is_none_or(|v| v.is_empty() || v.starts_with('-') || v.contains(char::is_whitespace))
            || v["repository"].as_str().is_none_or(|v| {
                v.split('/').count() != 2
                    || !v
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"_-/ .".contains(&b))
                    || v.contains(' ')
            })
        {
            return Err("PR policy requires exact owner/repo, remote and merge method".into());
        }
    }
    if v["command_recipes"].as_array().is_none_or(|a| {
        a.len() > 128
            || a.iter().any(|r| {
                r["argv"].as_array().is_none_or(|a| {
                    a.is_empty()
                        || a.len() > 100
                        || a.iter().any(|v| {
                            v.as_str()
                                .is_none_or(|s| s.len() > 8192 || s.contains('\0'))
                        })
                }) || !matches!(
                    r["kind"].as_str(),
                    Some("check" | "security" | "build" | "inspect" | "preview")
                )
            })
    }) {
        return Err(
            "Project recipes need bounded argv arrays and check/security/build/inspect/preview kinds".into(),
        );
    }
    if let Some(paths)=v.get("generated_outputs") {
        if paths.as_array().is_none_or(|a|a.len()>32||a.iter().any(|v|v.as_str().is_none_or(|p|!crate::project_resources::valid_output_path(p)))){
            return Err("Generated outputs must be exact relative paths, without patterns, state or dependency directories".into());
        }
    }
    Ok(())
}
pub fn valid_working_branch(s: &str) -> bool { valid_branch(s) && s != "waywr" && !s.starts_with("waywr/") }
pub fn valid_branch(s: &str) -> bool {
    !s.is_empty() && s != "HEAD" && s != "@" && !s.chars().any(char::is_control)
        && s.split('/').all(|part|!part.starts_with('.') && !part.ends_with(".lock"))
        && !s.starts_with(['-', '/', '.'])
        && !s.ends_with(['/', '.'])
        && !s.ends_with(".lock")
        && !s.chars().any(char::is_whitespace)
        && !s.contains(['~', '^', ':', '?', '*', '[', '\\'])
        && !s.contains("..")
        && !s.contains("@{")
        && !s.contains("//")
}
fn secret(path: &str) -> bool {
    path.split('/').any(|c| {
        matches!(
            c,
            ".git"
                | ".waywr"
                | ".env"
                | ".aws"
                | ".ssh"
                | ".codex"
                | ".claude"
                | "node_modules"
                | "target"
                | ".venv"
        ) || c.ends_with(".pem")
            || c.ends_with(".key")
            || c.starts_with(".env.")
    })
}
fn input_files(root: &Path) -> Result<BTreeMap<String, String>, String> {
    fn visit(root: &Path, dir: &Path, out: &mut BTreeMap<String, String>) -> Result<(), String> {
        for e in fs::read_dir(dir).map_err(|e| e.to_string())? {
            let e = e.map_err(|e| e.to_string())?;
            let p = e.path();
            let rel = p
                .strip_prefix(root)
                .map_err(|e| e.to_string())?
                .to_str()
                .ok_or("Non UTF8 input path")?
                .to_owned();
            if secret(&rel) {
                continue;
            }
            let ft = e.file_type().map_err(|e| e.to_string())?;
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                visit(root, &p, out)?
            } else if ft.is_file() {
                out.insert(rel, crate::execution::hash_file(&p)?);
            }
        }
        Ok(())
    }
    let mut out = BTreeMap::new();
    visit(root, root, &mut out)?;
    Ok(out)
}
pub fn policy(s: &Session) -> Result<Option<Value>, String> {
    let Some(mut v) = settings(s)? else {
        return Ok(None);
    };
    if let Some(privacy) = crate::project_privacy::load(&s.project)? {
        v["privacy_policy_sha256"] = json!(privacy.digest);
        v["privacy_artifacts"] = json!(privacy.artifacts.len());
    }
    let head = git(
        &s.project,
        &[
            "rev-parse",
            "--verify",
            &format!("{}^{{commit}}", text(&v, "baseline")?),
        ],
    )
    .ok();
    if v["completion"] == "checked-local" {
        v["human_validation"] = json!(review_before_local_delivery(&v, origin_default(&s.project).as_deref()));
    }
    if v["completion"] == "review-pr" {
        let remote = text(&v,"remote")?;
        let upstream = v["pr_base_remote"].as_str().filter(|r| !r.is_empty()).unwrap_or(remote);
        let repo = crate::pull_request::remote_repo(&s.project, upstream, false);
        let fork = crate::pull_request::remote_repo(&s.project, remote, true);
        let mut blockers = Vec::new();
        for result in [&repo, &fork] {
            if let Err(reason) = result { blockers.push(reason.clone()); }
        }
        if let Ok(base) = &repo && !base.eq_ignore_ascii_case(text(&v,"repository")?) {
            blockers.push("PR base remote differs from the selected repository".into());
        }
        if head.is_none() { blockers.push("Choose the existing PR head as the starting commit".into()); }
        v["pr_destination"] = json!({"number":text(&v,"pr_number")?.parse::<u64>().map_err(|e|e.to_string())?,
            "repository":repo.ok(),"head_repository":fork.ok(),"base":v["merge_target"],"remote":remote,"base_remote":upstream});
        v["baseline_commit"] = json!(head);
        v["human_validation"] = json!(false);
        v["ready"] = json!(blockers.is_empty());
        v["blockers"] = json!(blockers);
        return Ok(Some(v));
    }
    let target = v["target"].as_str().map(str::to_owned);
    let target_head = target.as_ref().and_then(|t| {
        git(
            &s.project,
            &[
                "rev-parse",
                "--verify",
                &format!("refs/heads/{t}^{{commit}}"),
            ],
        )
        .ok()
    });
    // A completed first import is a one-time setup choice. Resolve the next
    // approval against commits only while both refs still descend from it.
    if v["baseline_input"] == "initialize-files"
        && let Some(head) = &head {
        let imported: Option<String> = s.workflow.connection()?.query_row(
            "SELECT json_extract(record_json,'$.base_commit') FROM development_records
             WHERE kind='workflow' AND json_extract(record_json,'$.status')='delivered'
               AND json_extract(record_json,'$.policy.project_workflow.baseline_input')='initialize-files'
               AND json_extract(record_json,'$.policy.project_workflow.revision')=?1
               AND json_extract(record_json,'$.policy.project_workflow.target')=?2
               AND json_type(record_json,'$.base_commit')='text' ORDER BY rowid DESC LIMIT 1",
            rusqlite::params![v["revision"].as_i64(), target.as_deref()], |r| r.get(0))
            .optional().map_err(|e| e.to_string())?;
        if let Some(base) = imported
            && git(&s.project, &["merge-base", "--is-ancestor", &base, head]).is_ok()
            && target_head.as_ref().is_none_or(|tip| head == tip || git(&s.project, &["merge-base", "--is-ancestor", &base, tip]).is_ok()) {
            v["baseline_input"] = json!("committed");
        }
    }
    let mut blockers = vec![];
    if target.is_none() {
        blockers.push("Select a named target branch in F3 → Project");
    }
    if v["baseline_input"] == "committed" && head.is_none() && !(v["continue_on_target"] == true && target_head.is_some()) {
        blockers.push("No committed baseline: select an existing commit or explicitly initialize listed project files in F3 → Project");
    }
    if v["baseline_input"] == "initialize-files"
        && git(&s.project, &["rev-parse", "--verify", "HEAD"]).is_ok()
    {
        blockers.push("Initial-file import is only for a non-Git/unborn project; select a committed baseline for existing Git work");
    }
    if v["baseline_input"] == "initialize-files" {
        let files = input_files(&s.project)?;
        let manifest = json!({"version":1,"project":s.project,"files":files,"excluded":"Waywr state, credential locations, symlinks and dependency/build directories"});
        let digest = hash(&manifest)?;
        let path = s
            .project
            .join(".waywr/setup-inputs")
            .join(format!("{digest}.json"));
        write(&path, &manifest, true)?;
        v["input_manifest"] = json!({"path":path,"sha256":digest,"files":files.len(),"approval":"Initial scope approval authorizes this exact source baseline; changes invalidate it"});
    }
    // New projects start from the selected revision once and build later deliveries
    // on the working branch even if the user's primary checkout stays on main.
    let base = if v["continue_on_target"] == true && target_head.is_some() {
        target_head.as_ref()
    } else { head.as_ref() };
    v["baseline_commit"] = json!(base);
    v["target_commit"] = json!(target_head);
    v["blockers"] = json!(blockers);
    v["ready"] = json!(blockers.is_empty());
    Ok(Some(v))
}
pub fn snapshot(s: &Session) -> Result<Value, String> {
    Ok(
        json!({"version":1,"settings":settings(s)?,"effective":policy(s)?,"observed":detect(&s.project),"applies":"Future request approval; existing approved policies remain frozen"}),
    )
}
pub fn command(s: &Session, body: &Value) -> Result<Value, String> {
    if let Some(writer) = &s.workflow.writer {
        let b = body.clone();
        return writer.call(move |s| command(s, &b));
    }
    crate::conversation_store::valid_command(body, "project.setup").map_err(|e| e.to_string())?;
    let mut c = s.workflow.connection()?;
    let tx = c.transaction().map_err(|e| e.to_string())?;
    if let Some(out) = crate::conversation_store::prior(&tx, body)? {
        return Ok(out);
    }
    let previous = settings(s)?;
    let mut next = body["payload"]["settings"].clone();
    validate(&next)?;
    let revision = previous
        .as_ref()
        .map(|v| v["revision"].as_u64().unwrap_or(0))
        .unwrap_or(0);
    if body["payload"]["expected_revision"] != revision {
        return Err("Project setup changed; reload before saving".into());
    }
    next["revision"] = json!(revision + 1);
    // Reversible preferences only. Execution/import/publication wait for scope approval.
    write(&s.project.join(".waywr/workflow.json"), &next, false)?;
    crate::conversation_store::event(
        &tx,
        "project.setup_saved",
        None,
        &json!({"settings":next,"subject_id":body["payload"]["subject_id"],"applies":"future requests only"}),
    )?;
    let out = json!({"status":"accepted","revision":revision+1});
    crate::conversation_store::commit(&tx, body, &out)?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(out)
}
pub fn require_ready(policy: &Value) -> Result<(), String> {
    if policy["project_workflow"].is_object() && policy["project_workflow"]["ready"] != true {
        return Err(format!(
            "Project setup needs a decision: {}",
            policy["project_workflow"]["blockers"]
        ));
    }
    Ok(())
}
/// Called only after exact scope/policy approval, inside existing development initialization.
pub fn baseline(s: &Session, w: &Value) -> Result<Option<(String, String, String)>, String> {
    let p = &w["policy"]["project_workflow"];
    if !p.is_object() {
        return Ok(None);
    }
    require_ready(&w["policy"])?;
    if p["completion"] == "review-pr" {
        let commit = text(p,"baseline_commit")?.to_owned();
        return Ok(Some((commit.clone(),format!("PR #{}",p["pr_destination"]["number"]),commit)));
    }
    let target = text(p, "target")?.to_owned();
    let mut base = p["baseline_commit"].as_str().map(str::to_owned);
    if p["baseline_input"] == "initialize-files" {
        let manifest = read(Path::new(text(&p["input_manifest"], "path")?))?;
        if hash(&manifest)? != p["input_manifest"]["sha256"]
            || manifest["project"] != json!(s.project)
            || json!(input_files(&s.project)?) != manifest["files"]
        {
            return Err(
                "Approved initial source changed; preserve files and revise the baseline decision"
                    .into(),
            );
        }
        let directory = s
            .workflow
            .state
            .join("session/setup")
            .join(w["work_id"].as_str().ok_or("Work identity missing")?);
        let intent = directory.join("intent.json");
        write(
            &intent,
            &json!({"project":s.project,"target":target,"manifest_sha256":p["input_manifest"]["sha256"],"scope":w["scope_base"]}),
            true,
        )?;
        if !s.project.join(".git").exists() {
            git(&s.project, &["init", "-b", if p["continue_on_target"] == true {"main"} else {&target}])?;
        }
        exclude_state(&s.project)?;
        let commit_path = directory.join("baseline.json");
        let commit = if commit_path.exists() {
            text(&read(&commit_path)?, "commit")?.to_owned()
        } else {
            if git(&s.project, &["rev-parse", "HEAD"]).is_ok() {
                return Err(
                    "A commit appeared during initial baselining; preserve and reconcile".into(),
                );
            }
            let index = directory.join("index");
            let files = manifest["files"]
                .as_object()
                .ok_or("Initial file manifest missing")?;
            let run = |args: &[&str]| -> Result<String, String> {
                let out = Command::new("git")
                    .arg("-C")
                    .arg(&s.project)
                    .args(args)
                    .env("GIT_INDEX_FILE", &index)
                    .output()
                    .map_err(|e| e.to_string())?;
                if !out.status.success() {
                    return Err(String::from_utf8_lossy(&out.stderr).to_string());
                }
                Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
            };
            run(&["read-tree", "--empty"])?;
            for path in files.keys() {
                run(&["add", "--", path])?;
            }
            let tree = run(&["write-tree"])?;
            let commit = git(
                &s.project,
                &[
                    "-c",
                    "user.name=Waywr",
                    "-c",
                    "user.email=waywr@localhost",
                    "commit-tree",
                    &tree,
                    "-m",
                    "Explicitly approved project source baseline",
                ],
            )?;
            write(
                &commit_path,
                &json!({"commit":commit,"tree":tree,"manifest":p["input_manifest"]}),
                true,
            )?;
            commit
        };
        let current = git(
            &s.project,
            &["rev-parse", "--verify", &format!("refs/heads/{target}")],
        )
        .ok();
        if current.as_deref() != Some(&commit) {
            if current.is_some() {
                return Err("Initial target changed; preserve and reconcile".into());
            }
            git(
                &s.project,
                &[
                    "update-ref",
                    &format!("refs/heads/{target}"),
                    &commit,
                    "0000000000000000000000000000000000000000",
                ],
            )?;
        }
        if p["continue_on_target"] == true {
            let initial = git(&s.project, &["symbolic-ref","--short","HEAD"])?;
            if ref_head(&s.project,&initial).is_err() {
                git(&s.project,&["update-ref",&format!("refs/heads/{initial}"),&commit,""])?;
            } else if ref_head(&s.project,&initial)? != commit {
                return Err("The initial branch changed during import".into());
            }
        }
        // A new empty index can be initialized; preserve any pre-existing staged input.
        if git(&s.project, &["ls-files"])
            .unwrap_or_default()
            .is_empty()
        {
            git(&s.project, &["read-tree", &commit])?;
        }
        base = Some(commit);
    }
    let base = base.ok_or("Approved baseline unavailable")?;
    git(
        &s.project,
        &["cat-file", "-e", &format!("{base}^{{commit}}")],
    )?;
    if p["target_commit"].is_null() && p["baseline_input"] == "committed" {
        let intent = s
            .workflow
            .state
            .join("session/setup")
            .join(w["work_id"].as_str().ok_or("Work identity missing")?)
            .join("target.json");
        let current = ref_head(&s.project, &target).ok();
        if !intent.exists() && current.is_some() {
            return Err("A previously absent target appeared after approval; preserve and review its baseline".into());
        }
        write(
            &intent,
            &json!({"target":target,"base":base,"scope":w["scope_base"]}),
            true,
        )?;
        if current.as_deref() != Some(&base) {
            if current.is_some() {
                return Err("New target differs from saved creation intent".into());
            }
            git(
                &s.project,
                &[
                    "update-ref",
                    &format!("refs/heads/{target}"),
                    &base,
                    "0000000000000000000000000000000000000000",
                ],
            )?;
        }
    }
    let expected = p["target_commit"]
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| base.clone());
    Ok(Some((base, target, expected)))
}

pub fn target_checkout(project: &Path, target: &str) -> Result<Option<PathBuf>, String> {
    let listing = git(project, &["worktree", "list", "--porcelain"])?;
    for block in listing.split("\n\n") {
        if block
            .lines()
            .any(|l| l == format!("branch refs/heads/{target}"))
        {
            return block
                .lines()
                .find_map(|l| l.strip_prefix("worktree "))
                .map(PathBuf::from)
                .ok_or("Target worktree location missing".into())
                .map(Some);
        }
    }
    Ok(None)
}
pub fn ref_head(project: &Path, branch: &str) -> Result<String, String> {
    git(
        project,
        &[
            "rev-parse",
            "--verify",
            &format!("refs/heads/{branch}^{{commit}}"),
        ],
    )
}
/// Check paths the fast-forward will create, including ignored files. Avoid
/// walking unrelated untracked directories such as build output and .waywr.
pub(crate) fn checkout_blocker(
    owner: &Path,
    branch: &str,
    expected: &str,
    commit: &str,
) -> Result<Option<String>, String> {
    use std::os::unix::ffi::OsStrExt;

    let tracked = git(owner, &["status", "--porcelain=v1", "--untracked-files=no"])?;
    if !tracked.is_empty() {
        // The porcelain status has two status columns and a separating space.
        let first = tracked.lines().next().and_then(|line| line.get(3..)).unwrap_or(&tracked);
        return Ok(Some(format!(
            "Stash or commit your changes to {first} before updating {branch}.\n\nIn the checkout for {branch}, run `git status --short` to review your changes. To set all tracked edits aside temporarily, run `git stash push` in that checkout. If you commit them, Waywr checks the updated revision before delivery.\n\nLocal changes\n{tracked}"
        )));
    }
    let incoming = Command::new("git")
        .current_dir(owner)
        .args([
            "diff",
            "--name-only",
            "-z",
            "--no-renames",
            "--diff-filter=AT",
            expected,
            commit,
            "--",
        ])
        .output()
        .map_err(|e| e.to_string())?;
    if !incoming.status.success() {
        return Err(String::from_utf8_lossy(&incoming.stderr).into_owned());
    }
    for raw in incoming.stdout.split(|b| *b == 0).filter(|p| !p.is_empty()) {
        let path = Path::new(std::ffi::OsStr::from_bytes(raw));
        let mut prefix = PathBuf::new();
        for part in path.components() {
            prefix.push(part);
            let metadata = match fs::symlink_metadata(owner.join(&prefix)) {
                Ok(metadata) => metadata,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => break,
                Err(e) => return Err(e.to_string()),
            };
            if metadata.is_dir() && prefix != path {
                continue;
            }
            // A tracked file/directory may legitimately change type. Ask Git
            // which local entries would be displaced. No ignore filters here.
            let local = Command::new("git")
                .current_dir(owner)
                .args([
                    "--literal-pathspecs",
                    "ls-files",
                    "--others",
                    "--directory",
                    "--no-empty-directory",
                    "--",
                ])
                .arg(&prefix)
                .output()
                .map_err(|e| e.to_string())?;
            if !local.status.success() {
                return Err(String::from_utf8_lossy(&local.stderr).into_owned());
            }
            if !local.stdout.is_empty() {
                let files = String::from_utf8_lossy(&local.stdout);
                let first = files.lines().next().unwrap_or_default();
                return Ok(Some(format!(
                    "Move your copy of {first} outside the project folder.\n\nThe update to {branch} needs the same path as your local copy. After delivery, you can compare your saved copy with the new version.\n\nLocal paths to move\n{}",
                    files.trim_end()
                )));
            }
            break;
        }
    }
    Ok(None)
}

/// Inspect committed bytes, including intermediate revisions and tracked binaries.
/// Keep matched content and the operator's paths out of workflow records.
pub(crate) fn check_delivery_content(project: &Path, base: &str, tip: &str) -> Result<(), String> {
    check_delivery_content_in(project, project, base, tip)
}

pub(crate) fn check_delivery_content_in(project: &Path, repo: &Path, base: &str, tip: &str) -> Result<(), String> {
    let range = format!("{base}..{tip}");
    let objects = git(repo, &[
        "rev-list", "--objects", "--no-object-names", "--filter=object:type=blob",
        "--filter-provided-objects", &range,
    ])?;
    let blobs: Vec<_> = objects.lines().collect();
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let roots: Vec<_> = [Some(project), home.as_deref()].into_iter().flatten()
        .filter(|root| root.is_absolute() && root.parent().is_some()).collect();
    if roots.is_empty() {
        return Err("Privacy check requires an absolute checkout or home directory".into());
    }
    let privacy = crate::project_privacy::load(project)?;
    for batch in blobs.chunks(128) {
        if let Some(policy) = &privacy {
            crate::project_privacy::check_blobs(repo, batch, &policy.identifiers)?;
        }
        let mut grep = Command::new("git");
        grep.current_dir(repo).args(["grep", "--threads=1", "--no-textconv", "--no-color", "-aFl"]);
        for root in &roots {
            // The separator keeps sibling paths with a common name prefix distinct.
            grep.arg("-e").arg(root.join(""));
        }
        reject_blob_match(grep, batch, "machine-specific path")?;

        let mut secrets = Command::new("git");
        secrets.current_dir(repo).env("LC_ALL", "C").args([
            "grep", "--threads=1", "--no-textconv", "--no-color", "-aEl",
            "-e", "-----BEGIN ([A-Z0-9 ]+ )?PRIVATE KEY-----",
            "-e", "(gh[pousr]_[[:alnum:]]{36}|github_pat_[[:alnum:]_]{82})([^[:alnum:]_]|$)",
        ]);
        reject_blob_match(secrets, batch, "possible credential")?;
    }
    Ok(())
}

fn reject_blob_match(mut grep: Command, batch: &[&str], category: &str) -> Result<(), String> {
    let output = grep.args(batch).arg("--").output().map_err(|e| e.to_string())?;
    match output.status.code() {
        Some(1) => Ok(()),
        Some(0) => {
            let matches = String::from_utf8_lossy(&output.stdout);
            let blob = matches.lines().find(|id| batch.contains(id)).unwrap_or("unknown");
            Err(format!("Found a {category} in incoming Git blob {blob}. Prepare a clean submission from the last safe base. Keep the original evidence locally."))
        }
        _ => Err("Could not inspect incoming Git content for security and privacy findings".into()),
    }
}

pub fn advance_target(
    project: &Path,
    target: &str,
    expected: &str,
    commit: &str,
) -> Result<String, String> {
    if !valid_branch(target) {
        return Err("Target branch invalid".into());
    }
    git(project, &["merge-base", "--is-ancestor", expected, commit])?;
    let actual = ref_head(project, target)?;
    if actual == commit {
        return Ok(actual);
    }
    if actual != expected {
        return Err("Target branch advanced since approval/candidate; integrate and check its new revision before delivery".into());
    }
    check_delivery_content(project, expected, commit)?;
    if let Some(owner) = target_checkout(project, target)? {
        if let Some(blocker) = checkout_blocker(&owner, target, expected, commit)? {
            return Err(blocker);
        }
        if git(&owner, &["branch", "--show-current"])? != target {
            return Err("Target checkout ownership changed; preserved".into());
        }
        git(&owner, &["-c", "merge.autoStash=false", "merge", "--ff-only", "--no-overwrite-ignore", commit])?;
    } else {
        git(
            project,
            &[
                "update-ref",
                &format!("refs/heads/{target}"),
                commit,
                expected,
            ],
        )?;
    }
    ref_head(project, target)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn repo(project: &Path) -> String {
        git(project, &["init", "-b", "trunk"]).unwrap();
        fs::write(project.join("code.txt"), "committed input\n").unwrap();
        git(project, &["add", "code.txt"]).unwrap();
        git(
            project,
            &[
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@localhost",
                "commit",
                "-m",
                "baseline",
            ],
        )
        .unwrap();
        git(project, &["rev-parse", "HEAD"]).unwrap()
    }
    fn commit(project: &Path) -> String {
        git(project, &["add", "--all"]).unwrap();
        git(
            project,
            &[
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@localhost",
                "commit",
                "-m",
                "changed source",
            ],
        )
        .unwrap();
        git(project, &["rev-parse", "HEAD"]).unwrap()
    }
    #[test]
    fn ordinary_deliverable_rebases_merges_and_retires_only_merged_work() {
        let (_d, s) = crate::provider_selection::recovery_tests::fixture();
        repo(&s.project);
        exclude_state(&s.project).unwrap();
        git(&s.project, &["switch", "-c", DEFAULT_WORK_BRANCH]).unwrap();
        fs::write(s.project.join("feature.txt"), "feature").unwrap();
        let original = commit(&s.project);
        git(&s.project, &["switch", "trunk"]).unwrap();
        fs::write(s.project.join("other.txt"), "unrelated").unwrap();
        let dest = commit(&s.project);
        let work = json!({"work_id":"t-local","status":"delivered","delivery":{"kind":"checked-local","commit":original,"target":DEFAULT_WORK_BRANCH}});
        s.development_save("workflow","t-local",&work,"fixture.delivery").unwrap();
        let cmd = |action:&str,source:&str,tip:&str|json!({"command_id":action,"action":"delivery.manage","payload":{"operation":action,"work_id":"t-local","delivered_commit":original,"source_head":source,"destination":"trunk","destination_head":tip,"title":"Ship the feature","body":"Requested change."}});
        let apply = |v:&Value|crate::deliverable::command(&s,v);
        assert!(apply(&cmd("delete",&original,&dest)).unwrap_err().contains("Merge into trunk"));
        assert!(apply(&cmd("merge",&original,&original)).unwrap_err().contains("branch moved"));
        let rebase=cmd("rebase",&original,&dest);
        let rebased=apply(&rebase).unwrap();
        let tip=ref_head(&s.project,DEFAULT_WORK_BRANCH).unwrap();
        assert_ne!(tip,original);
        assert_eq!(rebased["delivery"]["source_head"],tip);
        assert_eq!(ref_head(&s.project,"trunk").unwrap(),dest);
        assert_eq!(git(&s.project,&["rev-parse","refs/waywr/archive/t-local/delivered"]).unwrap(),original);
        let merge=cmd("merge",&tip,&dest);
        let merged=apply(&merge).unwrap();
        assert_eq!(apply(&merge).unwrap(),merged);
        let head=ref_head(&s.project,"trunk").unwrap();
        assert_eq!(git(&s.project,&["show","-s","--format=%P", &head]).unwrap(),format!("{dest} {tip}"));
        assert_eq!(git(&s.project,&["show","-s","--format=%B",&head]).unwrap(),"Ship the feature\n\nRequested change.");
        assert_eq!(fs::read_to_string(s.project.join("feature.txt")).unwrap(),"feature");
        let delete=cmd("delete",&tip,&head);
        let deleted=apply(&delete).unwrap();
        assert_eq!(apply(&delete).unwrap(),deleted);
        assert!(ref_head(&s.project,DEFAULT_WORK_BRANCH).is_err());
        assert_eq!(ref_head(&s.project,"trunk").unwrap(),head);
    }
    #[test]
    fn ordinary_deliverable_conflicts_leave_both_branches_and_checkout_intact() {
        let (_d,s)=crate::provider_selection::recovery_tests::fixture();
        repo(&s.project);
        exclude_state(&s.project).unwrap();
        git(&s.project,&["switch","-c",DEFAULT_WORK_BRANCH]).unwrap();
        fs::write(s.project.join("code.txt"),"feature edit").unwrap();
        let original=commit(&s.project);
        git(&s.project,&["switch","trunk"]).unwrap();
        fs::write(s.project.join("code.txt"),"other edit").unwrap();
        let dest=commit(&s.project);
        s.development_save("workflow","t-conflict",&json!({"work_id":"t-conflict","status":"delivered","delivery":{"kind":"checked-local","commit":original,"target":DEFAULT_WORK_BRANCH}}),"fixture.delivery").unwrap();
        for op in ["merge","rebase"] {
            let input=json!({"command_id":op,"action":"delivery.manage","payload":{"operation":op,"work_id":"t-conflict","delivered_commit":original,"source_head":original,"destination":"trunk","destination_head":dest,"title":"Feature","body":""}});
            let error=crate::deliverable::command(&s,&input).unwrap_err();
            assert!(error.contains("Both branches retain"),"{error}");
            assert_eq!(ref_head(&s.project,"trunk").unwrap(),dest);
            assert_eq!(ref_head(&s.project,DEFAULT_WORK_BRANCH).unwrap(),original);
            assert_eq!(git(&s.project,&["status","--porcelain"]).unwrap(),"");
            assert_eq!(git(&s.project,&["worktree","list","--porcelain"]).unwrap().lines().filter(|l|l.starts_with("worktree ")).count(),1);
        }
    }
    #[test]
    fn ordinary_setup_retains_legacy_policy_and_makes_validation_choices_explicit() {
        let (_d, s) = crate::provider_selection::recovery_tests::fixture();
        assert!(settings(&s).unwrap().is_none());
        let before = crate::development::policy(&s).unwrap();
        assert!(before["project_workflow"].is_null());
        let head = repo(&s.project);
        initialize(&s.project).unwrap();
        let mut p = settings(&s).unwrap().unwrap();
        assert_eq!(p["target"], "waywr-work");
        assert_eq!(p["human_validation"], false);
        for (n, validation) in [(1, false), (2, true)] {
            p["human_validation"] = json!(validation);
            let out=command(&s,&json!({"command_id":format!("settings-{n}"),"action":"project.setup","payload":{"expected_revision":n,"settings":p}})).unwrap();
            assert_eq!(out["status"], "accepted");
            let effective = policy(&s).unwrap().unwrap();
            assert_eq!(effective["baseline_commit"], head);
            assert_eq!(effective["human_validation"], false, "Local review gates promotion to the target");
            assert_eq!(effective["ready"], true);
            p = settings(&s).unwrap().unwrap();
        }
        assert!(!s.project.join(".gitignore").exists());
        assert!(
            git(&s.project, &["status", "--porcelain"])
                .unwrap()
                .is_empty()
        );
    }
    #[test]
    fn ordinary_delivery_separates_working_branch_from_promotion_target() {
        let (_dir, s) = crate::provider_selection::recovery_tests::fixture();
        repo(&s.project);
        initialize(&s.project).unwrap();
        let mut saved = settings(&s).unwrap().unwrap();
        assert_eq!(saved["merge_target"], "trunk");
        assert_eq!(policy(&s).unwrap().unwrap()["human_validation"], false);
        saved["human_validation"] = json!(true); // A previous preference for pre-delivery review.
        for target in ["trunk","main","master","waywr-work"] {
            saved["target"] = json!(target);
            write(&s.project.join(".waywr/workflow.json"), &saved, false).unwrap();
            assert_eq!(policy(&s).unwrap().unwrap()["human_validation"], target != "waywr-work");
        }
    }
    #[test]
    fn ordinary_new_target_creation_reconciles_exact_intent_without_switching_primary() {
        let (_d, s) = crate::provider_selection::recovery_tests::fixture();
        let head = repo(&s.project);
        initialize(&s.project).unwrap();
        let mut v = settings(&s).unwrap().unwrap();
        v["target"] = json!("stable");
        write(&s.project.join(".waywr/workflow.json"), &v, false).unwrap();
        let policy = policy(&s).unwrap().unwrap();
        assert!(policy["target_commit"].is_null());
        let w = json!({"work_id":"new-target","scope_base":"approved","policy":{"project_workflow":policy}});
        let first = baseline(&s, &w).unwrap().unwrap();
        assert_eq!(first.2, head);
        assert_eq!(ref_head(&s.project, "stable").unwrap(), head);
        assert_eq!(baseline(&s, &w).unwrap(), Some(first));
        assert_eq!(
            git(&s.project, &["branch", "--show-current"]).unwrap(),
            "trunk"
        );
    }
    #[test]
    fn ordinary_delivery_rejects_a_project_identifier_in_an_intermediate_blob() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        git(root, &["init", "-b", "main"]).unwrap();
        let commit = |body: &str| {
            fs::write(root.join("public.txt"), body).unwrap();
            git(root, &["add", "public.txt"]).unwrap();
            crate::deliverable::local_git(root, &["commit", "-m", "fixture"]).unwrap();
            git(root, &["rev-parse", "HEAD"]).unwrap()
        };
        let base = commit("base");
        git(root, &["switch", "-c", "submission"]).unwrap();
        let value = "synthetic-private-contact";
        let leaked = commit(value);
        let tip = commit("clean tip");
        fs::create_dir_all(root.join(".waywr")).unwrap();
        let config = root.join(".waywr/privacy.json");
        write(&config, &json!({"identifiers":[{"value":value}]}), false).unwrap();
        let reason = advance_target(root, "main", &base, &tip).unwrap_err();
        assert_eq!(ref_head(root, "main").unwrap(), base);
        assert!(!reason.contains(value));
        let blob = git(root, &["rev-parse", &format!("{leaked}:public.txt")]).unwrap();
        write(
            &config,
            &json!({"identifiers":[{"value":value,"allow_blobs":[blob]}]}),
            false,
        )
        .unwrap();
        assert_eq!(advance_target(root, "main", &base, &tip).unwrap(), tip);
        let changed = commit(&format!("changed: {value}"));
        assert!(advance_target(root, "main", &tip, &changed).is_err());
        assert_eq!(ref_head(root, "main").unwrap(), tip);
    }

    #[test]
    fn ordinary_delivery_rejects_private_key_header_without_disclosing_content() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path();
        let base = repo(project);
        git(project, &["checkout", "-b", "candidate"]).unwrap();
        let header = ["-----BEGIN ", "OPENSSH PRIVATE KEY-----"].concat();
        fs::write(project.join("fixture.key"), format!("{header}\nsynthetic-only\n")).unwrap();
        let tip = commit(project);
        let reason = advance_target(project, "trunk", &base, &tip).unwrap_err();
        assert!(reason.contains("credential") && !reason.contains(&header));
        assert_eq!(ref_head(project, "trunk").unwrap(), base);
    }
    #[test]
    fn ordinary_delivery_checks_machine_paths_in_incoming_history() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path();
        let base = repo(project);
        git(project, &["checkout", "-b", "candidate"]).unwrap();
        let local = project.join("build").display().to_string();
        fs::write(project.join("code.txt"), &local).unwrap();
        commit(project);
        fs::write(project.join("code.txt"), "use the project root").unwrap();
        let clean_tip = commit(project);
        let reason = advance_target(project, "trunk", &base, &clean_tip).unwrap_err();
        assert!(reason.contains("machine-specific path") && !reason.contains(&local));
        assert_eq!(ref_head(project, "trunk").unwrap(), base);

        git(project, &["checkout", "-b", "replacement", &base]).unwrap();
        fs::write(project.join("program.bin"), [b"bin\0".as_slice(), local.as_bytes()].concat()).unwrap();
        let binary = commit(project);
        assert!(advance_target(project, "trunk", &base, &binary).is_err());
        assert_eq!(ref_head(project, "trunk").unwrap(), base);

        git(project, &["checkout", "-b", "portable", &base]).unwrap();
        fs::write(project.join("code.txt"), "Use ./build or /usr/bin/env").unwrap();
        let portable = commit(project);
        assert_eq!(advance_target(project, "trunk", &base, &portable).unwrap(), portable);
    }

    #[test]
    fn ordinary_target_advances_without_touching_dirty_primary_feature_checkout() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path();
        let base = repo(root);
        git(root, &["checkout", "-b", "feature"]).unwrap();
        fs::write(root.join("unrelated.txt"), "retain working input").unwrap();
        let tree = root.join("candidate");
        git(
            root,
            &[
                "worktree",
                "add",
                "-b",
                "governing",
                tree.to_str().unwrap(),
                &base,
            ],
        )
        .unwrap();
        fs::write(tree.join("code.txt"), "checked revision\n").unwrap();
        let result = commit(&tree);
        advance_target(root, "trunk", &base, &result).unwrap();
        assert_eq!(ref_head(root, "trunk").unwrap(), result);
        assert_eq!(git(root, &["branch", "--show-current"]).unwrap(), "feature");
        assert_eq!(
            fs::read_to_string(root.join("unrelated.txt")).unwrap(),
            "retain working input"
        );
        assert_eq!(
            fs::read_to_string(root.join("code.txt")).unwrap(),
            "committed input\n"
        );
        assert!(advance_target(root, "trunk", &base, &base).is_err());
        assert_eq!(ref_head(root, "trunk").unwrap(), result);
    }
    #[test]
    fn ordinary_missing_baseline_requires_explicit_exact_file_import_and_preserves_existing_policy()
    {
        let (_d, s) = crate::provider_selection::recovery_tests::fixture();
        fs::write(s.project.join("existing.txt"), "human-owned source").unwrap();
        initialize(&s.project).unwrap();
        assert_eq!(policy(&s).unwrap().unwrap()["ready"], false);
        let mut settings = settings(&s).unwrap().unwrap();
        settings["baseline_input"] = json!("initialize-files");
        settings["target"] = json!("release-line");
        write(&s.project.join(".waywr/workflow.json"), &settings, false).unwrap();
        let p = policy(&s).unwrap().unwrap();
        assert_eq!(p["ready"], true);
        assert!(!s.project.join(".git").exists());
        let w = json!({"work_id":"fixture-source","scope_base":"approved-scope","policy":{"project_workflow":p}});
        fs::write(s.project.join("existing.txt"), "changed after approval").unwrap();
        assert!(baseline(&s, &w).unwrap_err().contains("changed"));
        assert!(!s.project.join(".git").exists());
        fs::write(s.project.join("existing.txt"), "human-owned source").unwrap();
        let (base, target, _) = baseline(&s, &w).unwrap().unwrap();
        assert_eq!(policy(&s).unwrap().unwrap()["ready"], false, "An unrelated Git head must not silently change initial setup");
        let mut delivered = w.clone();
        delivered["status"] = json!("delivered");
        delivered["base_commit"] = json!(base);
        s.development_save("workflow", "fixture-source", &delivered, "development.delivered").unwrap();
        let followup = policy(&s).unwrap().unwrap();
        assert_eq!(followup["ready"], true, "The next plan should use the committed project");
        assert_eq!(followup["baseline_input"], "committed");
        assert_eq!(followup["baseline_commit"], base);
        assert_eq!(target, "release-line");
        assert_eq!(ref_head(&s.project, "main").unwrap(), base);
        assert_eq!(
            git(&s.project, &["show", &format!("{base}:existing.txt")]).unwrap(),
            "human-owned source"
        );
        assert_eq!(
            fs::read_to_string(s.project.join("existing.txt")).unwrap(),
            "human-owned source"
        );
    }
    #[test]
    fn ordinary_project_index_refreshes_nested_constraints_and_keeps_dirty_evidence_separate() {
        let (_d, s) = crate::provider_selection::recovery_tests::fixture();
        repo(&s.project);
        exclude_state(&s.project).unwrap();
        fs::create_dir_all(s.project.join("nested")).unwrap();
        fs::write(s.project.join("AGENTS.md"), "Root instructions").unwrap();
        fs::write(s.project.join("nested/AGENTS.md"), "Nested constraints").unwrap();
        fs::write(s.project.join("nested/source.go"), "source").unwrap();
        fs::write(s.project.join(".env"), "fixture only").unwrap();
        let first = commit(&s.project);
        let index = crate::project_knowledge::refresh(&s, &first).unwrap();
        assert!(index["paths"].get(".env").is_none());
        let applicable =
            crate::project_knowledge::applicable(&s.project, &first, &["nested/source.go".into()])
                .unwrap();
        assert_eq!(applicable.len(), 2);
        fs::write(
            s.project.join("nested/AGENTS.md"),
            "Updated nested constraints",
        )
        .unwrap();
        let observation = crate::project_knowledge::planning(&s).unwrap();
        assert_eq!(observation["head"], first);
        assert_eq!(
            observation["dirty_observations"][0]["path"],
            "nested/AGENTS.md"
        );
        let second = commit(&s.project);
        let refreshed = crate::project_knowledge::refresh(&s, &second).unwrap();
        assert!(
            refreshed["delta"]["changed_paths"]
                .as_array()
                .unwrap()
                .contains(&json!("nested/AGENTS.md"))
        );
        assert_eq!(
            crate::project_knowledge::applicable(&s.project, &first, &["nested/source.go".into()])
                .unwrap()[1]["text"],
            "Nested constraints"
        );
    }
}
