use std::io::{self, BufWriter, Write};
use std::path::Path;
use tempfile::NamedTempFile;

pub(super) fn write_file(
    path: &Path,
    allow_replace: bool,
    write: impl FnOnce(&mut dyn Write) -> io::Result<()>,
) -> io::Result<()> {
    // A native overwrite check only covers a file already at this path.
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
        if error.error.kind() != io::ErrorKind::Unsupported {
            return Err(error.error);
        }
        // exFAT on macOS lacks exclusive rename and hard links. Copy only
        // into a file we created, even if the destination appeared mid-save.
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
