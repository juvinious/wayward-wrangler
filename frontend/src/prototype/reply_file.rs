use std::{
    fs::{File, OpenOptions},
    io::{self, Read},
    os::unix::{fs::OpenOptionsExt, io::AsRawFd},
    path::{Component, Path},
};

use waywr_backend::development::MAX_REPLY_BYTES;

/// Resolve each component under the project selected at attach time. A renamed
/// directory stays pinned and symlinks cannot redirect a read outside it.
pub(super) fn append(root: &File, name: &str, reply: &str) -> io::Result<String> {
    let path = Path::new(name);
    if name.chars().any(char::is_control) || !waywr_backend::project_knowledge::allowed_path(name) {
        return Err(io::Error::other(
            "Choose a project text file outside excluded paths",
        ));
    }
    let mut file = root.try_clone()?;
    let mut parts = path.components().peekable();
    while let Some(component) = parts.next() {
        let part = match component {
            Component::CurDir => continue,
            Component::Normal(part) => part,
            _ => return Err(io::Error::other("Enter a path relative to the project")),
        };
        let directory = if parts.peek().is_some() {
            libc::O_DIRECTORY
        } else {
            0
        };
        let parent = format!("/proc/self/fd/{}", file.as_raw_fd());
        file = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | directory)
            .open(Path::new(&parent).join(part))?;
    }
    if !file.metadata()?.is_file() {
        return Err(io::Error::other("Choose a regular text file"));
    }
    let separator = if reply.is_empty() { "" } else { "\n\n" };
    let mut message = format!("{reply}{separator}Attached file: {name}\n");
    let too_large = || io::Error::other("Reply and file together must fit in 16,000 bytes");
    let remaining = MAX_REPLY_BYTES
        .checked_sub(message.len())
        .ok_or_else(too_large)?;
    let mut bytes = Vec::new();
    file.take(remaining as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > remaining {
        return Err(too_large());
    }
    let content =
        std::str::from_utf8(&bytes).map_err(|_| io::Error::other("Choose a UTF-8 text file"))?;
    if content
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return Err(io::Error::other(
            "Choose a text file without binary or terminal controls",
        ));
    }
    message.push_str(content);
    Ok(message)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::symlink};

    #[test]
    fn file_selection_is_bounded_to_ordinary_project_text() {
        let root = tempfile::tempdir().unwrap();
        let file = File::open(root.path()).unwrap();
        let other = tempfile::tempdir().unwrap();
        fs::write(other.path().join("export"), "outside").unwrap();
        symlink(other.path(), root.path().join("outside")).unwrap();
        symlink(other.path().join("export"), root.path().join("link")).unwrap();
        fs::write(root.path().join(".env"), "private").unwrap();
        fs::write(root.path().join("large"), vec![b'a'; MAX_REPLY_BYTES]).unwrap();
        fs::write(root.path().join("binary"), [0xff]).unwrap();
        for refused in [
            "outside/export",
            "link",
            "../export",
            "/etc/passwd",
            ".env",
            ".",
            "large",
            "binary",
        ] {
            assert!(append(&file, refused, "").is_err(), "{refused}");
        }
    }
}
