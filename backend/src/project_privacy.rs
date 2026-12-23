//! Project-local privacy rules. Only the policy digest and redacted results leave this module.
use crate::codec::sha256;
use regex::bytes::RegexSet;
use rustix::fs::{Mode, OFlags, openat};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs::File,
    io::{self, Read, Seek, Write},
    os::unix::fs::MetadataExt,
    path::{Component, Path, PathBuf},
    process::{Command, Stdio},
};

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Policy {
    pub identifiers: Vec<Rule>,
    pub artifacts: Vec<PathBuf>,
    #[serde(skip)]
    pub digest: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Rule {
    pub value: String,
    #[serde(default)]
    pub allow_blobs: Vec<String>,
    #[serde(default)]
    allow_artifacts: BTreeMap<PathBuf, String>,
}

fn valid_digest(value: &str, length: usize) -> bool {
    value.len() == length
        && value
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

// Pin each directory while descending. A replaced symlink cannot redirect a read.
fn open_regular(root: &Path, path: &Path) -> io::Result<File> {
    let mut dir = File::open(root)?;
    let mut parts = path.components().peekable();
    while let Some(Component::Normal(part)) = parts.next() {
        let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK;
        if parts.peek().is_none() {
            let file = File::from(openat(dir, part, flags, Mode::empty())?);
            if file.metadata()?.is_file() {
                return Ok(file);
            }
            break;
        }
        dir = File::from(openat(dir, part, flags | OFlags::DIRECTORY, Mode::empty())?);
    }
    Err(io::ErrorKind::InvalidInput.into())
}

fn bounded_read(reader: impl Read, limit: u64) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    reader
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Privacy scan read failed")?;
    if bytes.len() as u64 > limit {
        return Err("Privacy scan exceeds the supported size limit".into());
    }
    Ok(bytes)
}

pub(crate) fn load(project: &Path) -> Result<Option<Policy>, String> {
    let file = match open_regular(project, Path::new(".waywr/privacy.json")) {
        Ok(file) => file,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err("Cannot open the local project privacy policy".into()),
    };
    let bytes = bounded_read(file, 128 * 1024)?;
    let mut policy: Policy =
        serde_json::from_slice(&bytes).map_err(|_| "Invalid .waywr/privacy.json structure")?;
    if policy.artifacts.len() > 16 || policy.identifiers.len() > 64 {
        return Err("Too many project privacy rules or artifacts".into());
    }
    for path in &policy.artifacts {
        if !path
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
            || !path
                .to_str()
                .is_some_and(|s| s.ends_with(".tar.gz") || s.ends_with(".tgz"))
            || path.starts_with(".waywr")
            || path.starts_with(".git")
        {
            return Err(
                "Privacy artifacts must be project-relative .tar.gz or .tgz outputs".into(),
            );
        }
    }
    for rule in &policy.identifiers {
        if rule.value.is_empty()
            || rule.value.len() > 1024
            || rule.value.contains(['\0', '\n', '\r'])
            || rule
                .allow_blobs
                .iter()
                .any(|v| !valid_digest(v, 40) && !valid_digest(v, 64))
            || rule
                .allow_artifacts
                .iter()
                .any(|(p, d)| !policy.artifacts.contains(p) || !valid_digest(d, 64))
        {
            return Err("Invalid project privacy identifier or exact-content exception".into());
        }
    }
    policy.digest = sha256(&bytes);
    Ok(Some(policy))
}

pub(crate) fn confirm_policy(project: &Path, workflow: &Value) -> Result<(), String> {
    if workflow.is_object()
        && load(project)?.as_ref().map(|p| p.digest.as_str())
            != workflow["privacy_policy_sha256"].as_str()
    {
        return Err("Project privacy policy changed. Restore the approved file or start a new request with the updated policy.".into());
    }
    Ok(())
}

pub(crate) fn validate_receipt(result: &Value, packet: &Value) -> Result<(), String> {
    let workflow = &packet["policy"]["project_workflow"];
    if !workflow["privacy_policy_sha256"].is_string()
        || packet["qa_plan_operation"].is_string()
        || result["passed"] != true
    {
        return Ok(());
    }
    let row = result["checks"]
        .as_array()
        .and_then(|rows| rows.last())
        .ok_or("Missing release privacy check")?;
    if row["kind"] != "project_privacy"
        || row["success"] != true
        || row["policy_sha256"] != workflow["privacy_policy_sha256"]
        || result["checked_commit"] != packet["checked_commit"]
        || row["artifacts"].as_array().is_none_or(|entries| {
            Some(entries.len() as u64) != workflow["privacy_artifacts"].as_u64()
                || entries.iter().enumerate().any(|(i, a)| {
                    a["artifact"].as_u64() != Some(i as u64 + 1)
                        || a["sha256"].as_str().is_none_or(|d| !valid_digest(d, 64))
                })
        })
    {
        return Err("Passing check receipt lacks artifact evidence for the approved privacy policy and revision".into());
    }
    Ok(())
}

pub(crate) fn check_blobs(repo: &Path, batch: &[&str], rules: &[Rule]) -> Result<(), String> {
    for (index, rule) in rules.iter().enumerate() {
        let candidates: Vec<_> = batch
            .iter()
            .copied()
            .filter(|id| !rule.allow_blobs.iter().any(|a| a == id))
            .collect();
        if candidates.is_empty() {
            continue;
        }
        let error = "Could not inspect incoming blobs for project identifiers";
        let mut child = Command::new("git")
            .current_dir(repo)
            .args([
                "grep",
                "--threads=1",
                "--no-textconv",
                "--no-color",
                "-aFl",
                "-f",
                "-",
            ])
            .args(&candidates)
            .arg("--")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| error)?;
        let sent = child.stdin.take().unwrap().write_all(rule.value.as_bytes());
        let output = child.wait_with_output().map_err(|_| error)?;
        sent.map_err(|_| error)?;
        match output.status.code() {
            Some(1) => {}
            Some(0) => {
                let found = String::from_utf8_lossy(&output.stdout);
                let blob = found
                    .lines()
                    .find(|id| candidates.contains(id))
                    .unwrap_or("unknown");
                return Err(format!(
                    "Project privacy rule {} matched incoming Git blob {blob}.",
                    index + 1
                ));
            }
            _ => return Err(error.into()),
        }
    }
    Ok(())
}

#[derive(PartialEq)]
struct FileStamp(u64, u64, i64, i64, u64);

fn stamp(file: &File) -> Result<FileStamp, String> {
    let m = file
        .metadata()
        .map_err(|_| "Cannot inspect privacy artifact")?;
    Ok(FileStamp(
        m.dev(),
        m.ino(),
        m.ctime(),
        m.ctime_nsec(),
        m.len(),
    ))
}

pub(crate) struct ArtifactCheck {
    project: PathBuf,
    policy: Policy,
    before: Vec<Option<FileStamp>>,
    private_output: RegexSet,
}

impl ArtifactCheck {
    pub(crate) fn prepare(tree: &Path, expected: &str, combined: bool) -> Result<Self, String> {
        let project = tree
            .ancestors()
            .find(|p| p.ends_with(".waywr/worktrees"))
            .and_then(Path::parent)
            .and_then(Path::parent)
            .ok_or("Cannot locate project for artifact checks")?;
        let policy = load(project)?
            .filter(|p| p.digest == expected)
            .ok_or("Project privacy policy changed since approval")?;
        let mut before = Vec::new();
        for path in policy.artifacts.iter().filter(|_| combined) {
            match open_regular(tree, path) {
                Ok(file) => before.push(Some(stamp(&file)?)),
                Err(e) if e.kind() == io::ErrorKind::NotFound => before.push(None),
                Err(_) => {
                    return Err("Cannot inspect declared privacy artifact before build".into());
                }
            }
        }
        let private_output =
            RegexSet::new(policy.identifiers.iter().map(|r| regex::escape(&r.value)))
                .map_err(|_| "Cannot prepare project identifier scan")?;
        Ok(Self {
            private_output,
            project: project.into(),
            policy,
            before,
        })
    }

    pub(crate) fn withhold_output(&self, stdout: &[u8], stderr: &[u8]) -> bool {
        self.private_output.is_match(stdout) || self.private_output.is_match(stderr)
    }

    pub(crate) fn verify(&self, tree: &Path) -> Result<Vec<Value>, String> {
        if load(&self.project)?.is_none_or(|p| p.digest != self.policy.digest) {
            return Err("Project privacy policy changed during checks".into());
        }
        let mut artifacts = Vec::new();
        for (index, path) in self.policy.artifacts.iter().enumerate() {
            let file = open_regular(tree, path)
                .map_err(|_| format!("Missing or unsafe release artifact {}", index + 1))?;
            let current = stamp(&file)?;
            if self.before[index].as_ref() == Some(&current) {
                return Err(format!(
                    "Release artifact {} was not rebuilt during these checks",
                    index + 1
                ));
            }
            let bytes = bounded_read(&file, 64 << 20)?;
            if stamp(&file)? != current {
                return Err("Release artifact changed during inspection".into());
            }
            let digest = sha256(&bytes);
            let mut patterns = vec![
                "-----BEGIN ([A-Z0-9 ]+ )?PRIVATE KEY-----".into(),
                "(gh[pousr]_[A-Za-z0-9]{36}|github_pat_[A-Za-z0-9_]{82})(?-u:[^A-Za-z0-9_]|$)"
                    .into(),
            ];
            let home = std::env::var_os("HOME").map(PathBuf::from);
            for root in [Some(self.project.as_path()), home.as_deref()]
                .into_iter()
                .flatten()
                .filter(|p| p.is_absolute() && p.parent().is_some())
            {
                let root = root
                    .to_str()
                    .ok_or("Unsupported project or home path encoding")?;
                patterns.push(regex::escape(&format!("{root}/")));
            }
            for rule in &self.policy.identifiers {
                if rule.allow_artifacts.get(path) != Some(&digest) {
                    patterns.push(regex::escape(&rule.value));
                }
            }
            let matcher = RegexSet::new(patterns).map_err(|_| "Could not prepare privacy scan")?;
            if matcher.is_match(&bytes) || matcher.is_match(&decode_tarball(&bytes)?) {
                return Err(format!(
                    "Privacy finding in release artifact {} (SHA-256 {digest}).",
                    index + 1
                ));
            }
            artifacts.push(json!({"artifact":index + 1,"sha256":digest}));
        }
        Ok(artifacts)
    }
}

fn decode_tarball(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let error = "Cannot decode release artifact with gzip";
    let mut snapshot = tempfile::tempfile().map_err(|_| error)?;
    snapshot.write_all(bytes).map_err(|_| error)?;
    snapshot.rewind().map_err(|_| error)?;
    let mut gzip = Command::new("gzip")
        .arg("-dc")
        .env_remove("GZIP")
        .stdin(snapshot.try_clone().map_err(|_| error)?)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| error)?;
    let result = bounded_read(gzip.stdout.take().unwrap(), 256 << 20);
    if result.is_err() {
        let _ = gzip.kill();
    }
    let status = gzip.wait().map_err(|_| error)?;
    let data = result?;
    if !status.success() {
        return Err(error.into());
    }
    // Some tar readers accept a short first record as an empty archive.
    if !data.len().is_multiple_of(512) || !data.ends_with(&[0; 1024]) {
        return Err("Release artifact lacks a complete tar end marker".into());
    }
    snapshot.rewind().map_err(|_| error)?;
    let tar = Command::new("tar")
        .args(["-tzf", "-"])
        .env_remove("TAR_OPTIONS")
        .env_remove("GZIP")
        .stdin(snapshot)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|_| "Cannot verify tar format")?;
    if !tar.success() {
        return Err("Release artifact is not a readable tar archive".into());
    }
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::symlink};
    use tempfile::tempdir;

    #[test]
    fn ordinary_project_privacy_artifact_exception_is_scoped_to_one_rule_and_digest() {
        let root = tempdir().unwrap();
        let tree = root.path().join(".waywr/worktrees/test/integration");
        fs::create_dir_all(&tree).unwrap();
        let archive = tree.join("app.tgz");
        let config = root.path().join(".waywr/privacy.json");
        let package = |contents: &str| {
            fs::write(tree.join("payload"), contents).unwrap();
            assert!(
                Command::new("tar")
                    .current_dir(&tree)
                    .args(["-czf", "app.tgz", "payload"])
                    .status()
                    .unwrap()
                    .success()
            );
            fs::read(&archive).unwrap()
        };
        let value = "synthetic-private-contact";
        let allowed = package(value);
        let changed = package(&format!("new {value}"));
        let builtin = package(&format!("{}/local", root.path().display()));
        let policy = |ids: Value| {
            fs::write(
                &config,
                json!({"identifiers": ids, "artifacts":["app.tgz"]}).to_string(),
            )
            .unwrap();
            sha256(&fs::read(&config).unwrap())
        };
        let exception = json!({"value":value,"allow_artifacts":{"app.tgz":sha256(&allowed)}});
        let check = |digest: &str, bytes: &[u8]| {
            let scan = ArtifactCheck::prepare(&tree, digest, true).unwrap();
            fs::write(&archive, bytes).unwrap();
            scan.verify(&tree)
        };
        let digest = policy(json!([exception]));
        assert!(check(&digest, &allowed).is_ok());
        assert!(
            check(&digest, &changed)
                .unwrap_err()
                .contains("Privacy finding")
        );
        let digest = policy(json!([exception,{"value":"synthetic-private"}]));
        assert!(
            check(&digest, &allowed)
                .unwrap_err()
                .contains("Privacy finding")
        );
        let digest =
            policy(json!([{"value":"local","allow_artifacts":{"app.tgz":sha256(&builtin)}}]));
        assert!(
            check(&digest, &builtin)
                .unwrap_err()
                .contains("Privacy finding")
        );
        assert!(check(&digest, b"broken").unwrap_err().contains("gzip"));
        fs::write(tree.join("payload"), "plain text instead of a tar archive").unwrap();
        let gzip = Command::new("gzip")
            .current_dir(&tree)
            .args(["-nc", "payload"])
            .output()
            .unwrap();
        assert!(gzip.status.success());
        assert!(check(&digest, &gzip.stdout).unwrap_err().contains("tar"));
        let scan = ArtifactCheck::prepare(&tree, &digest, true).unwrap();
        assert!(scan.verify(&tree).unwrap_err().contains("not rebuilt"));
        fs::remove_file(&archive).unwrap();
        assert!(
            scan.verify(&tree)
                .unwrap_err()
                .contains("Missing or unsafe")
        );
        symlink(&config, &archive).unwrap();
        assert!(
            scan.verify(&tree)
                .unwrap_err()
                .contains("Missing or unsafe")
        );
        assert!(ArtifactCheck::prepare(&tree, &digest, true).is_err());
    }

    #[test]
    fn ordinary_project_privacy_changes_require_fresh_approval_without_disclosing_rules() {
        let root = tempdir().unwrap();
        fs::create_dir(root.path().join(".waywr")).unwrap();
        let path = root.path().join(".waywr/privacy.json");
        let value = "private-test-identifier";
        fs::write(&path, json!({"identifiers":[{"value":value}]}).to_string()).unwrap();
        let frozen = json!({"privacy_policy_sha256":load(root.path()).unwrap().unwrap().digest});
        confirm_policy(root.path(), &frozen).unwrap();
        fs::write(&path, "{}").unwrap();
        assert!(confirm_policy(root.path(), &frozen).is_err());
        fs::remove_file(&path).unwrap();
        assert!(confirm_policy(root.path(), &frozen).is_err());
        fs::write(&path, json!({value:"unexpected"}).to_string()).unwrap();
        assert!(
            !confirm_policy(root.path(), &frozen)
                .unwrap_err()
                .contains(value)
        );
    }
}
