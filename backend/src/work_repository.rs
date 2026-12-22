//! Project-owned object store for assignment branches and worktrees.
use crate::{development::git, session_store::Session};
use serde_json::Value;
use std::path::{Path, PathBuf};

pub(crate) fn root(s: &Session, work: &Value) -> PathBuf {
    if work["private_git"] == true {
        s.project.join(".waywr/repository.git")
    } else {
        s.project.clone()
    }
}

pub(crate) fn initialize(s: &Session, work: &Value) -> Result<(), String> {
    let repo = root(s, work);
    if repo == s.project {
        return Ok(());
    }
    let parent = repo.parent().ok_or("Missing repository parent")?;
    if parent.canonicalize().map_err(|e| e.to_string())? != parent {
        return Err("Private repository parent moved outside the project".into());
    }
    if std::fs::symlink_metadata(&repo).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound) {
        // Publish only a fully configured store. An interrupted initialization
        // leaves the final name available for the next fenced service tick.
        let name = format!("repository-{}.tmp", crate::execution::random_token()?);
        let staging = parent.join(&name);
        git(parent, &["init", "--bare", "--template=", &name])?;
        for (key, value) in [
            ("user.name", "Waywr"),
            ("user.email", "waywr@localhost"),
            ("commit.gpgSign", "false"),
            ("waywr.projectKey", s.key.as_str()),
        ] {
            git(
                &staging,
                &["--git-dir", ".", "config", "--local", key, value],
            )?;
        }
        std::fs::rename(staging, &repo).map_err(|e| e.to_string())?;
    }
    if repo.canonicalize().map_err(|e| e.to_string())? != repo
        || git(&repo, &["rev-parse", "--is-bare-repository"])? != "true"
        || git(&repo, &["config", "--local", "--get", "waywr.projectKey"])
            .ok()
            .as_deref()
            != Some(s.key.as_str())
    {
        return Err("Unexpected private Git repository. Existing files were preserved.".into());
    }
    Ok(())
}

/// Copy only the object graph named by the saved commit, without importing refs.
pub(crate) fn transfer(source: &Path, dest: &Path, commit: &str) -> Result<(), String> {
    if commit.len() != 40 || !commit.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("An exact Git commit is required for transfer".into());
    }
    if source == dest {
        return Ok(());
    }
    let object = format!("{commit}^{{commit}}");
    if git(dest, &["rev-parse", "--verify", &object])
        .ok()
        .as_deref()
        != Some(commit)
    {
        git(
            dest,
            &[
                "-c",
                "core.hooksPath=/dev/null",
                "fetch",
                "--no-tags",
                "--no-write-fetch-head",
                "--no-recurse-submodules",
                "--no-auto-maintenance",
                "--",
                source.to_str().ok_or("Unsupported local Git path")?,
                commit,
            ],
        )?;
        if git(dest, &["rev-parse", "--verify", &object])? != commit {
            return Err("Transferred Git object differs from the checked commit".into());
        }
    }
    Ok(())
}

pub(crate) fn source(s: &Session, commit: &str) -> PathBuf {
    let private = s.project.join(".waywr/repository.git");
    if private.is_dir()
        && private.canonicalize().ok().as_ref() == Some(&private)
        && git(
            &private,
            &["rev-parse", "--verify", &format!("{commit}^{{commit}}")],
        )
        .is_ok()
    {
        private
    } else {
        s.project.clone()
    }
}
