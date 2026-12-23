use super::*;

// Older failure records describe the working tree but do not fingerprint the index.
pub(super) fn saved_worker_snapshot(tree: &Path) -> Result<Value, String> {
    let mut snapshot = workspace_snapshot(tree)?;
    let index = git_bytes(tree, &["ls-files", "--stage", "-z"])?;
    let diff = git_bytes(
        tree,
        &["diff", "--no-ext-diff", "--no-textconv", "--binary", "HEAD"],
    )?;
    use std::os::unix::fs::PermissionsExt;
    let mut executables = Vec::new();
    for file in snapshot["untracked"].as_array().unwrap() {
        let name = strv(file, "path")?;
        if fs::symlink_metadata(tree.join(name))
            .map_err(|e| e.to_string())?
            .permissions()
            .mode()
            & 0o111
            != 0
        {
            executables.push(name.to_owned());
        }
    }
    snapshot["untracked_executables"] = json!(executables);
    snapshot["index_sha256"] = json!(sha256(&index));
    snapshot["worktree_diff_sha256"] = json!(sha256(&diff));
    Ok(snapshot)
}

pub(super) fn verify_saved_checkout(
    s: &Session,
    work: &Value,
    unit: &Value,
    saved: &Value,
) -> Result<Value, String> {
    let tree = Path::new(strv(unit, "worktree")?);
    if !tree.is_dir() {
        return Err("The saved worker checkout is missing".into());
    }
    let expected = worktree_path(s, strv(work, "work_id")?, strv(unit, "name")?)?;
    if tree != expected
        || tree.canonicalize().ok().as_deref() != Some(tree)
        || git(tree, &["rev-parse", "--show-toplevel"])?
            != tree.to_str().ok_or("Invalid worktree path")?
        || git(
            tree,
            &["rev-parse", "--path-format=absolute", "--git-common-dir"],
        )? != git(
            &crate::work_repository::root(s,work),
            &["rev-parse", "--path-format=absolute", "--git-common-dir"],
        )?
        || git(tree, &["symbolic-ref", "--short", "HEAD"])? != strv(unit, "branch")?
    {
        return Err("The saved worker checkout or branch changed".into());
    }
    let snapshot = saved_worker_snapshot(tree)?;
    let mut comparable = snapshot.clone();
    if saved.get("index_sha256").is_none() {
        git(tree, &["diff", "--cached", "--quiet", "HEAD", "--"])
            .map_err(|_| "The saved work predates index verification and has staged edits")?;
        let fields = comparable.as_object_mut().unwrap();
        fields.remove("index_sha256");
        fields.remove("worktree_diff_sha256");
        fields.remove("untracked_executables");
    }
    if comparable != *saved {
        return Err("The saved worker files have changed since the attempt ended".into());
    }
    let base = strv(unit, "base_commit")?;
    let head = strv(&snapshot, "head")?;
    git(tree, &["merge-base", "--is-ancestor", base, head])?;
    if head == base && snapshot["status"] == "" {
        return Err("No partial implementation was retained".into());
    }
    Ok(snapshot)
}

/// Validate the same local attempt identity for diagnosis and for dispatch.
fn settled_worker_selection(s: &Session, work: &Value, unit: &Value) -> Result<Value, String> {
    let key = strv(work, "work_id")?;
    let previous_op = strv(unit, "operation_id")?;
    let report = unit.get("assignment_outcome").or_else(|| unit.get("worker_report")
        .filter(|report| report["commit"] == ""));
    let (receipt, original) = settled_assignment(s, key, previous_op, "development-worker", report)?
        .ok_or("The original worker lacks a settled local failure receipt")?;
    let assignment = &original["assignment"];
    let selection = &original["execution"]["selection"];
    if receipt != unit["receipt"]
        || receipt["attempt_id"] != unit["attempt_id"]
        || original["project_key"] != s.key
        || original["scope_base"] != work["scope_base"]
        || original["requirement_generation"] != work["requirement_generation"]
        || [
            "unit_id",
            "attempt_revision",
            "branch",
            "base_commit",
            "paths",
            "role",
        ]
        .iter()
        .any(|k| assignment[k] != unit[k])
        || selection["profile_sha256"] != unit["selection"]["profile_sha256"]
    {
        return Err("The stopped attempt no longer matches this assignment".into());
    }
    Ok(selection.clone())
}

/// Advisory snapshot for a partial implementation in the current scope. A
/// coordinator decision always rechecks this proof and the checkout at dispatch.
pub(crate) fn worker_recovery(s: &Session, work: &Value, unit: &Value) -> Value {
    let verified = settled_worker_selection(s, work, unit).is_ok();
    let mut diagnosis = json!({
        "operation_id":unit["operation_id"], "attempt_id":unit["attempt_id"],
        "local_settlement": if verified { "verified" } else { "unconfirmed" },
        "suggested_action": if verified { "continue_worker" } else { "retrieve" }
    });
    if !verified {
        diagnosis["evidence_id"] = json!(format!("unit:{}", unit["unit_id"].as_str().unwrap_or("")));
    }
    diagnosis
}

pub(super) fn continue_worker(
    s: &Session,
    work: &Value,
    all: &[Value],
    unit: &Value,
    packet: &Value,
    decision_op: &str,
    reason: &str,
) -> Result<Value, String> {
    let unit_hash = hash(unit)?;
    let frozen = packet["units"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|record| {
            record["unit_id"] == unit["unit_id"]
                && record["status"] == "failed"
                && record["source_record"]["sha256"] == unit_hash
        });
    if !frozen
        || unit["status"] != "failed"
        || unit["role"] != "implementation"
        || unit["requirement_base"] != work["scope_base"]
        || unit["requirement_generation"] != work["requirement_generation"]
        || unit["supersede_pending"] == true
        || !unit["result_commit"].is_null()
        || !unit["retained_input_snapshot"].is_object()
    {
        return Err("Continuation needs the same stopped implementation and scope".into());
    }
    let selection = settled_worker_selection(s, work, unit)?;
    let previous_op = strv(unit, "operation_id")?;
    let profile = strv(&selection, "profile_id")?;
    let (_, approved) = crate::provider_selection::execution(
        s,
        "implementation",
        &unit["profile_override"],
        Some(profile),
        &work["policy"],
        reason,
    )?;
    if approved["profile_sha256"] != selection["profile_sha256"]
        || approved["profile_id"] != profile
    {
        return Err(
            "The worker’s original profile is no longer available under this policy".into(),
        );
    }
    let others: Vec<_> = all
        .iter()
        .filter(|other| {
            other["unit_id"] != unit["unit_id"]
                && !(matches!(other["status"].as_str(), Some("planned" | "ready"))
                    && other["start_after"]
                        .as_array()
                        .is_some_and(|deps| deps.contains(&unit["name"])))
        })
        .cloned()
        .collect();
    let paths: Vec<String> =
        serde_json::from_value(unit["paths"].clone()).map_err(|e| e.to_string())?;
    validate_write_ownership(&paths, &[], &others)?;
    let snapshot = verify_saved_checkout(s, work, unit, &unit["retained_input_snapshot"])?;
    let snapshot_hash = hash(&snapshot)?;
    if unit["saved_work"]["snapshot_sha256"] == snapshot_hash {
        return Err("The continued worker stopped again without changing the saved work".into());
    }
    let mut next = fresh_worker_revision(unit)?;
    next["saved_work"] = json!({"instructions":reason,"source_operation":decision_op,"source_sha256":unit_hash,
        "previous_operation":previous_op,"profile_sha256":selection["profile_sha256"],
        "snapshot_sha256":snapshot_hash});
    next.as_object_mut().unwrap().remove("fallback_profile");
    next["requested_profile"] = json!(profile);
    next["continuation_snapshot"] = snapshot;
    Ok(next)
}
