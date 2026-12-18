//! Resolve a registered project on ordinary open, before renewal or service attach.
use super::{
    FileLock, err, read, registry, request, service_socket, session, verify_previous_service, write,
};
use serde_json::json;
use std::{
    fs, io,
    os::{fd::AsRawFd, unix::fs::MetadataExt},
    path::Path,
    process::Command,
};

pub(super) fn directory_identity(project: &Path) -> io::Result<serde_json::Value> {
    let meta = fs::metadata(project)?;
    Ok(json!({"device":meta.dev(),"inode":meta.ino()}))
}

pub(super) fn adopt_if_moved(project: &Path, state: &Path, args: &[String]) -> io::Result<()> {
    let index = registry(args)?.join("locations.json");
    if !index.try_exists()? {
        return Ok(());
    }
    let config: toml::Value =
        toml::from_str(&fs::read_to_string(project.join(".waywr/project.toml"))?).map_err(err)?;
    let key = config
        .get("project_key")
        .and_then(toml::Value::as_str)
        .filter(|k| k.len() == 32 && k.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| err("Invalid project key"))?;
    let document = read(&index).map_err(err)?;
    let Some(previous) = document["projects"].get(key) else {
        return Ok(());
    };
    let next = json!({"project":project,"state":state});
    if *previous == next {
        return Ok(());
    }
    let old = Path::new(
        previous["project"]
            .as_str()
            .ok_or_else(|| err("Invalid registered project location"))?,
    );
    let old_state = old.join(".waywr/state");
    if state != project.join(".waywr/state")
        || previous["state"] != json!(old_state)
        || !old.is_absolute()
        || old.join(".waywr/project.toml").try_exists()?
        || old_state.join("project-identity.json").try_exists()?
    {
        return Err(err(format!(
            "Project already has a registered location at {}. Automatic adoption requires a moved project with its local state.",
            old.display()
        )));
    }
    if read(&state.join("project-identity.json")).map_err(err)?
        != json!({"schema_version":1,"project_key":key})
    {
        return Err(err("Moved state identity differs from the project"));
    }
    let entries = document["projects"]
        .as_object()
        .ok_or_else(|| err("Invalid location registry"))?;
    if document["schema_version"] != 1
        || entries
            .iter()
            .any(|(k, v)| k != key && v["state"] == next["state"])
    {
        return Err(err("Conflicting project location registration"));
    }
    let unit = format!("waywr-{key}.service");
    let directory = directory_identity(project)?;
    let recorded = &document["directory_ids"][key];
    if !recorded.is_null() && *recorded != directory {
        return Err(err(
            "Project folder differs from the registered directory; automatic relocation refused",
        ));
    }
    // Check the exact owner inside the dispatch fence immediately before stopping.
    // A legacy running owner can prove the identity even without a registry inode.
    let verify = |active: bool| {
        if active {
            verify_moved_owner(project, state, old, key, &unit, args)?;
            if recorded.is_null() {
                // Persist the live proof before shutdown so a crash can resume offline.
                let _lock =
                    FileLock::exclusive(&registry(args)?.join("registry.lock")).map_err(err)?;
                let mut current = read(&index).map_err(err)?;
                if current["projects"][key] != *previous {
                    return Err(err(
                        "Project registration changed during owner verification",
                    ));
                }
                current["directory_ids"][key] = directory.clone();
                write(&index, &current, false).map_err(err)?;
            }
        } else if *recorded != directory {
            return Err(err(
                "Older offline registration has no directory identity to verify this move",
            ));
        }
        Ok(())
    };
    super::super::rust_maintenance::stop_quiescent_verified(project, state, key, false, verify)
        .map_err(|e| err(format!("Could not adopt the moved project: {e}")))?;
    let _service = FileLock::exclusive(&state.join("session/service.lock")).map_err(err)?;
    let _registry = FileLock::exclusive(&registry(args)?.join("registry.lock")).map_err(err)?;
    let mut current = read(&index).map_err(err)?;
    let entries = current["projects"]
        .as_object()
        .ok_or_else(|| err("Invalid location registry"))?;
    if current["schema_version"] != 1
        || entries.get(key) != Some(previous)
        || entries
            .iter()
            .any(|(k, v)| k != key && v["state"] == next["state"])
    {
        return Err(err("Project location registration changed during adoption"));
    }
    // Journal first. A failed service startup can finish the same repair on its next open.
    write(
        &state.join("pending-location.json"),
        &json!({"project_key":key,"previous":old,"project":project}),
        true,
    )
    .map_err(err)?;
    current["directory_ids"][key] = directory;
    current["projects"][key] = next;
    write(&index, &current, false).map_err(err)?;
    Ok(())
}

fn verify_moved_owner(
    project: &Path,
    state: &Path,
    old: &Path,
    key: &str,
    unit: &str,
    args: &[String],
) -> io::Result<()> {
    let owner = read(&state.join("supervision/owner.json")).map_err(err)?;
    let release = owner["release_id"]
        .as_str()
        .filter(|_| owner["project_key"] == key)
        .ok_or_else(|| err("Invalid moved service identity"))?;
    let socket = service_socket(project, args, key)?;
    let mut peer = session(
        socket
            .to_str()
            .ok_or_else(|| err("Invalid project socket path"))?,
        key,
        release,
        "command",
    )?;
    let mut credentials: libc::ucred = unsafe { std::mem::zeroed() };
    let mut len = std::mem::size_of_val(&credentials) as libc::socklen_t;
    if unsafe {
        libc::getsockopt(
            peer.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&raw mut credentials).cast(),
            &mut len,
        )
    } != 0
    {
        return Err(io::Error::last_os_error());
    }
    let pid = credentials.pid;
    let main = Command::new("systemctl")
        .args(["--user", "show", "--property=MainPID", "--value", unit])
        .output()?;
    if pid <= 1
        || !main.status.success()
        || String::from_utf8_lossy(&main.stdout).trim() != pid.to_string()
    {
        return Err(err("Project service and socket ownership differ"));
    }
    verify_previous_service(
        old,
        &old.join(".waywr/state"),
        key,
        release,
        &fs::read(format!("/proc/{pid}/cmdline"))?,
        &fs::read_link(format!("/proc/{pid}/exe"))?,
    )?;
    let reply = request(&mut peer, "session.location", "folder-move", json!({}))?;
    if reply.kind == "session.location_result" {
        let meta = fs::metadata(state)?;
        if reply.body["key"] == key
            && reply.body["device"] == meta.dev()
            && reply.body["inode"] == meta.ino()
        {
            return Ok(());
        }
    } else if reply.kind == "error" && reply.body["message"] == "Unknown request" {
        // Older services still hold this exact file open across rename. A copied
        // directory (including its identity marker) cannot have the same lock.
        let lock = fs::metadata(state.join("session/service.lock"))?;
        for entry in fs::read_dir(format!("/proc/{pid}/fd"))? {
            if let Ok(m) = fs::metadata(entry?.path())
                && m.dev() == lock.dev()
                && m.ino() == lock.ino()
            {
                return Ok(());
            }
        }
    }
    Err(err(
        "Running service owns a different state directory; location preserved",
    ))
}
