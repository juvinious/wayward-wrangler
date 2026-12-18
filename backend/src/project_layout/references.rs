//! Project-local storage paths. Runtime callers receive paths anchored to the
//! selected project. Frozen records are read through their original content hash.
use super::err;
use crate::execution::{read, write};
use rusqlite::{Connection, params};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    path::{Component, Path, PathBuf},
};

const ORIGINS: &str = "project-paths-v1.json";

pub(crate) fn stored<'a>(project: &Path, path: &'a Path) -> &'a Path {
    match path.strip_prefix(project) {
        Ok(p) if p.as_os_str().is_empty() => Path::new("."),
        Ok(p) => p,
        Err(_) => path,
    }
}

pub(crate) fn anchored(project: &Path, path: &Path) -> Result<PathBuf, String> {
    if path.components().any(|part| part == Component::ParentDir) {
        return Err("Project reference contains a parent traversal".into());
    }
    Ok(if path == Path::new(".") {
        project.to_owned()
    } else {
        project.join(path)
    })
}

// Only mutable service-owned locations; never rewrite text, approval policies,
// recovery proofs, nested result payloads, or their hashes.
fn development_paths(kind: &str) -> &'static [&'static str] {
    match kind {
        "workflow" => &[
            "/integration_worktree",
            "/generated_resources/path",
            "/last_coordinator_result/evidence",
            "/evidence_context/state_file",
        ],
        "unit" | "submission_revision" | "failed_worker_revision" => &[
            "/worktree",
            "/resource_intent/path",
            "/evidence",
            "/generated_resources/path",
            "/evidence_context/state_file",
        ],
        "discussion_context" => &["/evidence_context/state_file"],
        "cleanup" => &["/path"],
        "candidate" => &["/checkout", "/service_checkout"],
        _ => &[],
    }
}

fn fields(
    record: &mut Value,
    pointers: &[&str],
    mut convert: impl FnMut(&Path) -> Result<PathBuf, String>,
) -> Result<bool, String> {
    let mut changed = false;
    for pointer in pointers {
        if let Some(slot) = record.pointer_mut(pointer)
            && let Some(path) = slot.as_str()
        {
            let new = convert(Path::new(path))?;
            if new != Path::new(path) {
                *slot = json!(new);
                changed = true;
            }
        }
    }
    Ok(changed)
}

pub(crate) fn store_development(
    project: &Path,
    kind: &str,
    record: &mut Value,
) -> Result<(), String> {
    fields(record, development_paths(kind), |p| {
        Ok(stored(project, p).to_owned())
    })
    .map(|_| ())
}

pub(crate) fn open_development(
    project: &Path,
    kind: &str,
    record: &mut Value,
) -> Result<(), String> {
    fields(record, development_paths(kind), |p| anchored(project, p)).map(|_| ())
}

fn origins(state: &Path, key: &str) -> Result<BTreeSet<PathBuf>, String> {
    let file = state.join(ORIGINS);
    if !file.try_exists().map_err(err)? {
        return Ok(BTreeSet::new());
    }
    let v = read(&file)?;
    if v["project_key"] != key {
        return Err("Project path metadata belongs to another project".into());
    }
    serde_json::from_value(v["previous_projects"].clone()).map_err(err)
}

/// Dispatch must reopen the verified project even when an older approved
/// policy still records the name it had when the operator approved it.
pub(crate) fn dispatch_project(state: &Path, key: &str, saved: &Path) -> Result<PathBuf, String> {
    if state.ends_with(".waywr/state") {
        let root = state
            .parent()
            .and_then(Path::parent)
            .ok_or("Missing project root")?;
        if saved == Path::new(".") || saved == root || origins(state, key)?.contains(saved) {
            return Ok(root.to_owned());
        }
        if state.join(ORIGINS).exists() {
            return Err("Dispatch project differs from the registered project".into());
        }
    }
    if !saved.is_absolute() {
        return Err("External state requires an explicit project location".into());
    }
    Ok(saved.to_owned())
}

// Old immutable result/continuation documents retain their recorded absolute
// names. Resolve only into THIS state's tree; never open the old machine path.
pub(crate) fn evidence_file(
    s: &crate::session_store::Session,
    saved: &str,
) -> Result<PathBuf, String> {
    let state = &s.workflow.state;
    let path = Path::new(saved);
    let mut candidate = anchored(&s.project, path)?;
    if !candidate.starts_with(state) && path.is_absolute() {
        for old in origins(state, &s.key)?.iter().rev() {
            if let Ok(suffix) = path.strip_prefix(old.join(".waywr/state")) {
                candidate = state.join(suffix);
                break;
            }
        }
    }
    if !candidate.starts_with(state) {
        return Err("Evidence reference leaves project state".into());
    }
    let actual = candidate.canonicalize().map_err(|e| {
        format!(
            "Cannot open project evidence {}: {e}",
            stored(&s.project, &candidate).display()
        )
    })?;
    if !actual.starts_with(state.canonicalize().map_err(err)?) {
        return Err("Evidence file leaves project state".into());
    }
    Ok(actual)
}

pub(super) fn normalize(
    project: &Path,
    state: &Path,
    key: &str,
    previous: Option<&Path>,
) -> Result<(), String> {
    if state != project.join(".waywr/state") {
        return Ok(());
    }
    let marker = state.join(ORIGINS);
    let mut old = origins(state, key)?;
    if previous.is_none() && marker.try_exists().map_err(err)? {
        return Ok(());
    }
    if let Some(previous) = previous {
        old.insert(previous.to_owned());
    }
    let mut db = Connection::open(state.join("state.sqlite")).map_err(err)?;
    let tx = db.transaction().map_err(err)?;
    let has = |name: &str| {
        tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1)",
            [name],
            |r| r.get::<_, bool>(0),
        )
        .map_err(err)
    };
    let history = has("request_history_requests")?;
    if history {
        // An earlier move release updated log_path but preserved the creation
        // root in the same project-owned request. Recover that provenance once.
        let mut q=tx.prepare("SELECT DISTINCT json_extract(record_json,'$.project'),json_extract(record_json,'$.log_path') FROM request_history_requests").map_err(err)?;
        for row in q
            .query_map([], |r| {
                Ok((
                    r.get::<_, Option<String>>(0)?,
                    r.get::<_, Option<String>>(1)?,
                ))
            })
            .map_err(err)?
        {
            if let (Some(root), Some(log)) = row.map_err(err)? {
                let root = PathBuf::from(root);
                if root.is_absolute()
                    && root.parent().is_some()
                    && root != project
                    && (Path::new(&log).starts_with(project.join(".waywr/history"))
                        || Path::new(&log).starts_with(".waywr/history")
                        || previous
                            .is_some_and(|p| Path::new(&log).starts_with(p.join(".waywr/history"))))
                {
                    old.insert(root);
                }
            }
        }
    }
    let relative = |path: &Path| {
        if path.starts_with(project) {
            return Ok(stored(project, path).to_owned());
        }
        for origin in old.iter().rev() {
            if path.starts_with(origin) {
                return Ok(stored(origin, path).to_owned());
            }
        }
        Ok(path.to_owned())
    };
    for (table, kind_column) in [
        ("development_records", "kind"),
        ("request_history_requests", "'history'"),
    ] {
        if !has(table)? {
            continue;
        }
        let mut q = tx
            .prepare(&format!(
                "SELECT rowid,record_json,{kind_column} FROM {table} ORDER BY rowid"
            ))
            .map_err(err)?;
        let mut update = tx
            .prepare(&format!("UPDATE {table} SET record_json=?1 WHERE rowid=?2"))
            .map_err(err)?;
        let rows = q
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })
            .map_err(err)?;
        for row in rows {
            let (id, raw, kind) = row.map_err(err)?;
            let columns = if table == "request_history_requests" {
                &["/log_path", "/summary_path"][..]
            } else {
                development_paths(&kind)
            };
            if columns.is_empty() {
                continue;
            }
            let mut v: Value = serde_json::from_str(&raw).map_err(err)?;
            if fields(&mut v, columns, relative)? {
                update.execute(params![v.to_string(), id]).map_err(err)?;
            }
        }
    }
    tx.commit().map_err(err)?;
    write(
        &marker,
        &json!({"project_key":key,"previous_projects":old}),
        false,
    )
}
