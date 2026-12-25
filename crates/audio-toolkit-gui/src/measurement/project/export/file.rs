use std::io::{self, BufWriter, Write};
use std::path::Path;
use tempfile::NamedTempFile;

pub(super) fn write_file(
    path: &Path,
    allow_replace: bool,
    write: impl FnOnce(&mut dyn Write) -> io::Result<()>,
) -> io::Result<()> {
    // Even after confirmation, use exclusive creation if the file disappeared.
    let replace = allow_replace && path.symlink_metadata().is_ok();
    let directory = path.parent().unwrap_or(Path::new("."));
    #[cfg(unix)]
    let (mut file, permissions) = export_file(directory, path)?;
    #[cfg(not(unix))]
    let mut file = NamedTempFile::new_in(directory)?;
    {
        let mut writer = BufWriter::new(file.as_file_mut());
        write(&mut writer)?;
        writer.flush()?;
    }
    #[cfg(unix)]
    if let Some(permissions) = permissions {
        file.as_file().set_permissions(permissions)?;
    }
    if replace {
        file.persist(path)?;
    } else if let Err(error) = file.persist_noclobber(path) {
        copy_if_unsupported(path, error)?;
    }
    Ok(())
}

fn copy_if_unsupported(path: &Path, error: tempfile::PersistError) -> io::Result<()> {
    // macOS exFAT reports Unsupported for exclusive rename. Linux shared
    // folders can report PermissionDenied when tempfile tries a hard link.
    let kind = error.error.kind();
    if kind != io::ErrorKind::Unsupported
        && !(cfg!(unix) && kind == io::ErrorKind::PermissionDenied)
    {
        return Err(error.error);
    }
    let mut source = error.file.reopen()?;
    let mut output = std::fs::File::create_new(path)?;
    if let Err(error) = io::copy(&mut source, &mut output) {
        // The destination may have been replaced while the copy ran.
        #[cfg(unix)]
        if let (Ok(created), Ok(current)) = (output.metadata(), path.symlink_metadata()) {
            use std::os::unix::fs::MetadataExt;
            if (created.dev(), created.ino()) == (current.dev(), current.ino()) {
                let _ = std::fs::remove_file(path);
            }
        }
        return Err(error);
    }
    Ok(())
}

#[cfg(unix)]
fn export_file(
    directory: &Path,
    path: &Path,
) -> io::Result<(NamedTempFile, Option<std::fs::Permissions>)> {
    use std::fs::Permissions;
    use std::os::unix::fs::PermissionsExt;

    match path.metadata() {
        Ok(metadata) => {
            let file = NamedTempFile::new_in(directory)?;
            let mode = metadata.permissions().mode() & 0o777;
            Ok((file, Some(Permissions::from_mode(mode))))
        }
        // Let the umask set the mode just as it would for a new regular file.
        Err(error) if error.kind() == io::ErrorKind::NotFound => tempfile::Builder::new()
            .permissions(Permissions::from_mode(0o666))
            .tempfile_in(directory)
            .map(|file| (file, None)),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[cfg(unix)]
    #[test]
    fn filesystems_without_exclusive_rename_or_links_can_still_create_new_files() {
        let dir = tempfile::tempdir().unwrap();
        let fallback = |path: &Path, kind: io::ErrorKind, bytes: &[u8]| {
            let mut file = NamedTempFile::new_in(dir.path()).unwrap();
            file.write_all(bytes).unwrap();
            copy_if_unsupported(
                path,
                tempfile::PersistError {
                    error: kind.into(),
                    file,
                },
            )
        };

        for kind in [io::ErrorKind::Unsupported, io::ErrorKind::PermissionDenied] {
            let path = dir.path().join(format!("{kind:?}.frd"));
            fallback(&path, kind, b"first").unwrap();
            let conflict = fallback(&path, kind, b"second").unwrap_err();

            assert_eq!(conflict.kind(), io::ErrorKind::AlreadyExists);
            assert_eq!(fs::read(path).unwrap(), b"first");
        }
    }

    #[test]
    fn a_file_created_during_serialization_survives_the_export() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("woofer.frd");

        let result = write_file(&path, true, |writer| {
            writer.write_all(b"1000\t0\t0\n")?;
            fs::write(&path, "other response")
        });

        assert_eq!(fs::read_to_string(path).unwrap(), "other response");
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::AlreadyExists);
    }
}
