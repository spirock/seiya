//! Project-scoped text I/O through an already opened directory.
//! A project is an already opened directory; model text cannot select it.
use super::text_proposal::TextProposal;
use std::{
    ffi::CString,
    fs::File,
    io::{self, Read, Write},
    os::{
        fd::{AsRawFd, FromRawFd, RawFd},
        unix::ffi::OsStrExt,
    },
};

fn name(value: &[u8]) -> io::Result<CString> {
    CString::new(value).map_err(|_| io::ErrorKind::InvalidInput.into())
}

fn open_at(parent: RawFd, name: &CString, flags: i32) -> io::Result<File> {
    // SAFETY: parent is held open by the caller and name is NUL terminated.
    let fd = unsafe {
        libc::openat(
            parent,
            name.as_ptr(),
            flags | libc::O_CLOEXEC | libc::O_NOFOLLOW,
            0o600,
        )
    };
    if fd < 0 {
        Err(io::Error::last_os_error())
    } else {
        // SAFETY: successful openat returned a new descriptor owned here.
        Ok(unsafe { File::from_raw_fd(fd) })
    }
}

pub(super) fn read_text(project: &File, proposal: &TextProposal<'_>) -> io::Result<String> {
    let path = name(proposal.path.as_os_str().as_bytes())?;
    let text = read_entry(project, &path)?.text;
    TextProposal::parse(
        proposal.path.to_str().ok_or(io::ErrorKind::InvalidInput)?,
        &text,
    )
    .map_err(|_| io::ErrorKind::InvalidData)?;
    Ok(text)
}

pub(super) fn read_workspace_file(project: &File, path: &std::path::Path) -> io::Result<String> {
    let mut parts = path.iter().peekable();
    let mut parent = project.try_clone()?;
    while let Some(part) = parts.next() {
        let part = name(part.as_bytes())?;
        if parts.peek().is_none() {
            let text = read_entry(&parent, &part)?.text;
            TextProposal::validate_text(&text).map_err(|_| io::ErrorKind::InvalidData)?;
            return Ok(text);
        }
        parent = open_at(
            parent.as_raw_fd(),
            &part,
            libc::O_RDONLY | libc::O_DIRECTORY,
        )?;
    }
    Err(io::ErrorKind::InvalidInput.into())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Revision {
    pub(super) text: String,
    device: u64,
    inode: u64,
    mode: u32,
}

fn read_entry(project: &File, path: &CString) -> io::Result<Revision> {
    use std::os::unix::fs::MetadataExt;
    let file = open_at(project.as_raw_fd(), path, libc::O_RDONLY | libc::O_NONBLOCK)?;
    let meta = file.metadata()?;
    if !meta.is_file() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut bytes = Vec::new();
    file.take((super::text_proposal::MAX_TEXT_BYTES + 1) as u64)
        .read_to_end(&mut bytes)?;
    let text = String::from_utf8(bytes).map_err(|_| io::ErrorKind::InvalidData)?;
    if text.len() > super::text_proposal::MAX_TEXT_BYTES {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(Revision {
        text,
        device: meta.dev(),
        inode: meta.ino(),
        mode: meta.mode(),
    })
}

#[cfg(target_os = "macos")]
pub(super) fn revision(project: &File, proposal: &TextProposal<'_>) -> io::Result<Revision> {
    read_entry(project, &name(proposal.path.as_os_str().as_bytes())?)
}

#[cfg(target_os = "macos")]
pub(super) fn replace_text(
    project: &File,
    proposal: &TextProposal<'_>,
    expected: &Revision,
) -> Result<(Revision, String), &'static str> {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let path =
        name(proposal.path.as_os_str().as_bytes()).map_err(|_| "text_destination_changed")?;
    let backup = format!(".seiya-{}.bak", uuid::Uuid::new_v4());
    let candidate = name(backup.as_bytes()).map_err(|_| "text_edit_failed")?;
    let dir = project.as_raw_fd();
    let mut file = open_at(
        dir,
        &candidate,
        libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL,
    )
    .map_err(|_| "text_edit_failed")?;
    let publish = (|| {
        // Restrict this increment to ordinary data files. Executable text
        // and files shared through hardlinks are not edited.
        let current = open_at(dir, &path, libc::O_RDONLY | libc::O_NONBLOCK)
            .and_then(|f| f.metadata())
            .map_err(|_| "text_edit_conflict")?;
        if !current.is_file() || current.nlink() != 1 || current.mode() & 0o7111 != 0 {
            return Err("text_edit_unsupported");
        }
        file.write_all(proposal.text.as_bytes())
            .map_err(|_| "text_edit_failed")?;
        file.set_permissions(std::fs::Permissions::from_mode(expected.mode & 0o666))
            .map_err(|_| "text_edit_failed")?;
        file.sync_all().map_err(|_| "text_edit_failed")?;
        if read_entry(project, &path).as_ref().ok() != Some(expected) {
            return Err("text_edit_conflict");
        }
        // SAFETY: both names are owned for this call and relative to the
        // same live descriptor. Swap preserves the exact displaced entry.
        if unsafe {
            libc::renameatx_np(
                dir,
                candidate.as_ptr(),
                dir,
                path.as_ptr(),
                libc::RENAME_SWAP,
            )
        } != 0
        {
            return Err("text_edit_failed");
        }
        Ok(())
    })();
    if let Err(code) = publish {
        // SAFETY: candidate is still this call's unpublished temporary file.
        unsafe { libc::unlinkat(dir, candidate.as_ptr(), 0) };
        return Err(code);
    }
    // Never discard the displaced file, even if an external process changed
    // the destination between the version check and the filesystem exchange.
    let meta = file.metadata().map_err(|_| "text_edit_result_unknown")?;
    project.sync_all().map_err(|_| "text_edit_result_unknown")?;
    if read_entry(project, &candidate).as_ref().ok() != Some(expected) {
        return Err("text_edit_result_unknown");
    }
    Ok((
        Revision {
            text: proposal.text.into(),
            device: meta.dev(),
            inode: meta.ino(),
            mode: meta.mode(),
        },
        backup,
    ))
}

pub(crate) fn create_text(project: &File, proposal: &TextProposal<'_>) -> io::Result<()> {
    publish_text(project, proposal, |file| {
        file.write_all(proposal.text.as_bytes())
    })
}

#[cfg(target_os = "macos")]
pub(super) fn create_text_via_shell(project: &File, proposal: &TextProposal<'_>) -> io::Result<()> {
    use std::process::{Command, Stdio};
    let basename = proposal
        .path
        .file_name()
        .ok_or(io::ErrorKind::InvalidInput)?;
    let parents = proposal.path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let mut directory = project.try_clone()?;
    for component in parents {
        let entry = name(component.as_bytes())?;
        // SAFETY: this is a validated, single relative component and the
        // directory stays open while creating and reopening the child.
        if unsafe { libc::mkdirat(directory.as_raw_fd(), entry.as_ptr(), 0o700) } == 0 {
            directory.sync_all()?;
        } else {
            let error = io::Error::last_os_error();
            if error.kind() != io::ErrorKind::AlreadyExists {
                return Err(error);
            }
        }
        directory = open_at(
            directory.as_raw_fd(),
            &entry,
            libc::O_RDONLY | libc::O_DIRECTORY,
        )?;
    }
    let target = TextProposal {
        path: std::path::Path::new(basename),
        text: proposal.text,
    };
    publish_text(&directory, &target, |file| {
        let status = Command::new("/bin/sh")
            .env_clear()
            .args([
                "-c",
                "printf '%s' \"$1\"",
                "seiya-create-text",
                proposal.text,
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::from(file.try_clone()?))
            .stderr(Stdio::null())
            .status()?;
        if status.success() {
            Ok(())
        } else {
            Err(io::Error::other("text shell write failed"))
        }
    })
}

fn publish_text(
    project: &File,
    proposal: &TextProposal<'_>,
    write: impl FnOnce(&mut File) -> io::Result<()>,
) -> io::Result<()> {
    if !project.metadata()?.is_dir() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    use std::path::Component::Normal;
    let mut components = proposal.path.components();
    let (Some(Normal(basename)), None) = (components.next(), components.next()) else {
        return Err(io::ErrorKind::InvalidInput.into());
    };
    let final_name = name(basename.as_bytes())?;
    let dir = project.as_raw_fd();
    let temp = name(format!(".seiya-{}.tmp", uuid::Uuid::new_v4()).as_bytes())?;
    let mut file = open_at(dir, &temp, libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL)?;
    let result = (|| {
        write(&mut file)?;
        file.sync_all()?;
        // SAFETY: both pathnames are in the same held directory. linkat
        // publishes without overwriting; an existing symlink is a collision.
        if unsafe { libc::linkat(dir, temp.as_ptr(), dir, final_name.as_ptr(), 0) } != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    })();
    // SAFETY: same held directory and this call's unique temporary name.
    let unlink = unsafe { libc::unlinkat(dir, temp.as_ptr(), 0) };
    result?;
    if unlink != 0 {
        return Err(io::Error::other(
            "text published; temporary cleanup not confirmed",
        ));
    }
    project
        .sync_all()
        .map_err(|_| io::Error::other("text published; directory sync not confirmed"))
}

#[cfg(test)]
mod tests {
    use super::super::approval::{Approvals, Operation};
    use super::*;
    use serde_json::json;
    use std::{fs, os::unix::fs::symlink};

    #[cfg(target_os = "macos")]
    #[test]
    fn shell_creates_missing_parents_without_following_symlinks_or_overwriting() {
        let root = crate::job_store::tests::directory();
        let outside = crate::job_store::tests::directory();
        let project = File::open(&root).unwrap();
        symlink(&outside, root.join("linked")).unwrap();
        let blocked = TextProposal::parse_shell("linked/folder/init.sql", "outside").unwrap();
        assert!(create_text_via_shell(&project, &blocked).is_err());
        assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
        let sql =
            TextProposal::parse_shell("database/init.sql", "-- literal $(printf nope)\n").unwrap();
        create_text_via_shell(&project, &sql).unwrap();
        assert_eq!(
            fs::read_to_string(root.join("database/init.sql")).unwrap(),
            sql.text
        );
        assert_eq!(
            create_text_via_shell(&project, &sql).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        fs::remove_dir_all(root).unwrap();
        fs::remove_dir_all(outside).unwrap();
    }

    #[test]
    fn create_is_exclusive_and_never_follows_a_symlink() {
        let root = crate::job_store::tests::directory();
        let inside = root.join("project");
        let outside = root.join("other");
        fs::create_dir(&inside).unwrap();
        fs::create_dir(&outside).unwrap();
        symlink(&outside, inside.join("escape")).unwrap();
        let project = File::open(&inside).unwrap();
        let proposal = TextProposal::parse("notes.md", "notes\n").unwrap();
        create_text(&project, &proposal).unwrap();
        assert_eq!(
            fs::read_to_string(inside.join("notes.md")).unwrap(),
            "notes\n"
        );
        assert_eq!(
            create_text(&project, &proposal).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        assert!(create_text(
            &project,
            &TextProposal::parse("escape/notes.md", "outside").unwrap()
        )
        .is_err());
        symlink(outside.join("notes.md"), inside.join("link.md")).unwrap();
        assert_eq!(
            create_text(
                &project,
                &TextProposal::parse("link.md", "outside").unwrap()
            )
            .unwrap_err()
            .kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(fs::read_dir(outside).unwrap().count(), 0);
        assert_eq!(fs::read_dir(&inside).unwrap().count(), 3);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn approved_creation_is_bound_to_the_exact_preview_and_cannot_replay() {
        let root = crate::job_store::tests::directory();
        let project = File::open(&root).unwrap();
        let approvals = Approvals::default();
        let preview = TextProposal::parse("notes.md", "approved\n").unwrap();
        let operation = Operation {
            session: uuid::Uuid::new_v4(),
            project: uuid::Uuid::new_v4(),
            tool: "text_create",
            arguments: json!({"path":preview.path,"text":preview.text}),
        };
        let now = std::time::Instant::now();
        let execute = |id, candidate: &Operation| {
            approvals
                .consume(id, candidate, now)
                .map_err(|_| "approval_required")?;
            let proposal = TextProposal::parse(
                candidate.arguments["path"]
                    .as_str()
                    .ok_or("invalid_preview")?,
                candidate.arguments["text"]
                    .as_str()
                    .ok_or("invalid_preview")?,
            )?;
            create_text(&project, &proposal).map_err(|_| "write_failed")
        };
        let approval = approvals.approve(operation.clone(), now).unwrap();
        let mut tampered = operation.clone();
        tampered.arguments["text"] = json!("not approved");
        assert_eq!(execute(approval, &tampered), Err("approval_required"));
        assert!(!root.join("notes.md").exists());
        execute(approval, &operation).unwrap();
        assert_eq!(execute(approval, &operation), Err("approval_required"));
        assert_eq!(
            fs::read_to_string(root.join("notes.md")).unwrap(),
            preview.text
        );
        fs::remove_dir_all(root).unwrap();
    }
}
