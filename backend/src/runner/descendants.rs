//! A host runner executes one assignment. Linux reparents its orphaned
//! descendants here, even when a tool starts a new process group or session.
use std::{
    fs, io,
    os::fd::{AsRawFd, FromRawFd, OwnedFd},
    thread,
    time::{Duration, Instant},
};

pub(super) fn adopt() -> Result<(), String> {
    if unsafe { libc::prctl(libc::PR_SET_CHILD_SUBREAPER, 1, 0, 0, 0) } == -1 {
        return Err(format!(
            "Cannot supervise assignment children: {}",
            io::Error::last_os_error()
        ));
    }
    Ok(())
}

// Called only in the dedicated host process after reaping the runtime itself.
fn children_remain() -> io::Result<bool> {
    loop {
        match unsafe { libc::waitpid(-1, std::ptr::null_mut(), libc::WNOHANG) } {
            0 => return Ok(true),
            -1 => {
                let error = io::Error::last_os_error();
                match error.raw_os_error() {
                    Some(libc::ECHILD) => return Ok(false),
                    Some(libc::EINTR) => continue,
                    _ => return Err(error),
                }
            }
            _ => continue,
        }
    }
}

fn signal_children(signal: i32) -> io::Result<()> {
    let group = fs::read("/proc/self/cgroup")?;
    for task in fs::read_dir("/proc/self/task")? {
        let ids = match fs::read_to_string(task?.path().join("children")) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            ids => ids?,
        };
        for id in ids.split_whitespace() {
            let pid = id.parse::<i32>().map_err(io::Error::other)?;
            let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) as libc::c_int };
            if fd < 0 {
                let error = io::Error::last_os_error();
                if error.raw_os_error() == Some(libc::ESRCH) {
                    continue;
                }
                return Err(error);
            }
            let pinned = unsafe { OwnedFd::from_raw_fd(fd) };
            // Verify this pinned process is still our child, including when
            // it was reparented across a process group or session boundary.
            let mut info = unsafe { std::mem::zeroed::<libc::siginfo_t>() };
            if unsafe {
                libc::waitid(
                    libc::P_PIDFD,
                    pinned.as_raw_fd() as u32,
                    &mut info,
                    libc::WEXITED | libc::WNOHANG | libc::WNOWAIT,
                )
            } < 0
            {
                let error = io::Error::last_os_error();
                if error.raw_os_error() == Some(libc::ECHILD) {
                    continue;
                }
                return Err(error);
            }
            match fs::read(format!("/proc/{pid}/cgroup")) {
                Ok(actual) if actual == group => {}
                Ok(_) => {
                    return Err(io::Error::other(
                        "Assignment child moved outside its host cgroup",
                    ));
                }
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                Err(error) => return Err(error),
            }
            if unsafe {
                libc::syscall(
                    libc::SYS_pidfd_send_signal,
                    pinned.as_raw_fd(),
                    signal,
                    0,
                    0,
                )
            } < 0
            {
                let error = io::Error::last_os_error();
                if error.raw_os_error() != Some(libc::ESRCH) {
                    return Err(error);
                }
            }
        }
    }
    Ok(())
}

pub(super) fn settle() -> Result<(), String> {
    let started = Instant::now();
    while children_remain().map_err(|e| e.to_string())? {
        let elapsed = started.elapsed();
        if elapsed >= Duration::from_secs(5) {
            return Err(
                "Could not confirm that this assignment's remaining children stopped".into(),
            );
        }
        if elapsed >= Duration::from_millis(500) {
            let signal = if elapsed >= Duration::from_secs(2) {
                libc::SIGKILL
            } else {
                libc::SIGTERM
            };
            signal_children(signal)
                .map_err(|e| format!("Could not stop assignment children: {e}"))?;
        }
        thread::sleep(Duration::from_millis(50));
    }
    Ok(())
}
