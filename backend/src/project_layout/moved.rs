//! Finish an accepted project move under the coordinator service's ownership lock.
use super::err;
use crate::execution::{read, write};
use serde_json::json;
use std::{
    fs,
    path::{Component, Path},
    process::Command,
};

pub fn finish_project_move(project: &Path, state: &Path, key: &str) -> Result<(), String> {
    let journal = state.join("pending-location.json");
    if !journal.try_exists().map_err(err)? {
        return super::references::normalize(project, state, key, None);
    }
    let mut entry = read(&journal)?;
    let old = Path::new(
        entry["previous"]
            .as_str()
            .ok_or("Missing previous project location")?,
    );
    if entry["project_key"] != key
        || entry["project"] != json!(project)
        || state != project.join(".waywr/state")
        || !old.is_absolute()
        || old == project
        || old.components().any(|c| c == Component::ParentDir)
    {
        return Err("Pending move does not match this project".into());
    }
    let repair = repair_worktrees(old, project)
        .and_then(|()| super::references::normalize(project, state, key, Some(old)));
    if let Err(reason) = repair {
        entry["error"] = json!(reason);
        write(&journal, &entry, false)?;
        return Err(reason);
    }
    fs::remove_file(journal).map_err(err)
}

fn repair_worktrees(old: &Path, project: &Path) -> Result<(), String> {
    repair_links(old,project,Path::new(".git"))?;
    repair_links(old,project,Path::new(".waywr/repository.git"))
}

fn repair_links(old: &Path, project: &Path, metadata: &Path) -> Result<(), String> {
    // Git's administrative back-pointers let us locate retained dirty worktrees
    // even when the moved worktree's own .git file no longer resolves.
    let admin = project.join(metadata).join("worktrees");
    if !admin.try_exists().map_err(err)? {
        return Ok(());
    }
    if admin.canonicalize().map_err(err)? != admin {
        return Err("Worktree metadata leaves this checkout".into());
    }
    let mut paths = Vec::new();
    for item in fs::read_dir(&admin).map_err(err)? {
        let item = item.map_err(err)?;
        if !item.file_type().map_err(err)?.is_dir() {
            continue;
        }
        let admin_path = item.path();
        let back = fs::read_to_string(admin_path.join("gitdir")).map_err(err)?;
        let pointer = Path::new(back.trim_end());
        let Ok(relative) = pointer.strip_prefix(old.join(".waywr/worktrees")) else {
            continue;
        };
        if relative.file_name().is_none_or(|n| n != ".git")
            || relative
                .components()
                .any(|c| !matches!(c, Component::Normal(_)))
        {
            return Err("Invalid linked worktree location".into());
        }
        let moved = project.join(".waywr/worktrees").join(relative);
        if moved.canonicalize().map_err(|_| {
            format!(
                "Moved worktree is missing its Git link at {}",
                moved.display()
            )
        })? != moved
        {
            return Err("Moved worktree Git link leaves its recorded directory".into());
        }
        let link = fs::read_to_string(&moved).map_err(err)?;
        let target = Path::new(
            link.trim_end()
                .strip_prefix("gitdir: ")
                .ok_or("Invalid worktree Git link")?,
        );
        if target != old.join(metadata).join("worktrees").join(item.file_name()) && target != admin_path {
            return Err("Moved worktree points to different Git metadata".into());
        }
        paths.push(moved.parent().ok_or("Invalid worktree path")?.to_owned());
    }
    if paths.is_empty() {
        return Ok(());
    }
    let mut command = Command::new("git");
    command.current_dir(project);
    if metadata != Path::new(".git") { command.arg("--git-dir").arg(project.join(metadata)); }
    let result = command
        .args(["worktree", "repair"])
        .args(&paths)
        .output()
        .map_err(err)?;
    if !result.status.success() {
        return Err(format!(
            "Worktree repair failed: {}",
            String::from_utf8_lossy(&result.stderr)
        ));
    }
    Ok(())
}
