use super::{
    file::{open_regular, same_file, Locked},
    FileError,
};
use anyhow::{ensure, Result};
use redb::{backends::FileBackend, StorageBackend};
use std::{fs::File, path::Path, sync::Arc, time::SystemTime};

/// Keep the original file open so a replacement cannot reuse its identity.
pub(super) struct Stamp {
    pub(super) identity: Arc<File>,
    attributes: Attributes,
    contents: ContentCheck,
}

impl Stamp {
    pub(super) fn read(path: &Path) -> Result<Self> {
        let file = open_regular(path)?;
        let backend = FileBackend::new(file.try_clone()?);
        Self::capture(Arc::new(file), &backend, false)
    }

    pub(super) fn capture(
        identity: Arc<File>,
        backend: &impl StorageBackend,
        whole_file: bool,
    ) -> Result<Self> {
        let attributes = Attributes::read(&identity)?;
        let contents = ContentCheck::project(
            &identity,
            backend,
            attributes.length,
            whole_file || attributes.coarse(),
        )?;
        Ok(Self {
            identity,
            attributes,
            contents,
        })
    }

    /// Save As may replace a non-project file. A failed commit may leave
    /// a database that needs repair. Neither has a trusted redb header.
    pub(super) fn whole_file(file: File) -> Result<Self> {
        let backend = FileBackend::new(file.try_clone()?);
        Self::capture(Arc::new(file), &backend, true)
    }

    pub(super) fn remember_before_repair(&mut self, copy: &File) -> Result<()> {
        // Preserve the original digest on retry, even if the copy changed.
        if !matches!(self.contents, ContentCheck::Whole(_)) {
            self.contents =
                ContentCheck::whole(&FileBackend::new(copy.try_clone()?), self.attributes.length)?;
        }
        Ok(())
    }

    pub(super) fn is_empty(&self) -> bool {
        self.attributes.length == 0
    }

    pub(super) fn verify_digest(&self, expected: [u8; 32]) -> Result<()> {
        let actual = match self.contents {
            ContentCheck::Whole(hash) => hash,
            ContentCheck::Project { .. } => digest(
                &FileBackend::new(self.identity.try_clone()?),
                self.attributes.length,
            )?,
        };
        ensure!(actual == expected, FileError::ExternalChange);
        Ok(())
    }

    pub(super) fn open_current(&self, path: &Path) -> Result<File> {
        Ok(self.open_with_attributes(path)?.0)
    }

    fn open_with_attributes(&self, path: &Path) -> Result<(File, Attributes)> {
        ensure!(!path.is_symlink(), FileError::ExternalChange);
        let file = open_regular(path)?;
        let attributes = Attributes::read(&file)?;
        // exFAT can advance mtime on chmod. A full digest lets us compare
        // the actual contents even when both timestamps have changed.
        ensure!(
            same_file(&file, &self.identity)?
                && attributes.length == self.attributes.length
                && (attributes.modified == self.attributes.modified
                    || matches!(self.contents, ContentCheck::Whole(_))),
            FileError::ExternalChange
        );
        Ok((file, attributes))
    }

    pub(super) fn check(&self, path: &Path, locked: Option<&Locked>) -> Result<Attributes> {
        let (file, attributes) = self.open_with_attributes(path)?;
        let changed = attributes.changed != self.attributes.changed;
        // On Windows only the locking handle can read the protected bytes.
        match locked {
            Some(backend) => self
                .contents
                .check(backend.clone(), self.attributes.length, changed),
            None => self
                .contents
                .check(FileBackend::new(file), self.attributes.length, changed),
        }?;
        // A lock protects the inode. The path could have been replaced
        // while we were reading the database or hashing a large file.
        self.recheck(path, &attributes)?;
        Ok(attributes)
    }

    pub(super) fn recheck(&self, path: &Path, verified: &Attributes) -> Result<()> {
        let (_, attributes) = self.open_with_attributes(path)?;
        // Even if an editor restores mtime, ctime can reveal a write to
        // bytes we already verified.
        ensure!(attributes == *verified, FileError::ExternalChange);
        Ok(())
    }

    pub(super) fn confirm_path(&self, path: &Path) -> Result<()> {
        self.recheck(path, &self.attributes)
    }

    pub(super) fn confirm(self, stage: &Self, path: &Path) -> Result<Self> {
        ensure!(
            same_file(&self.identity, &stage.identity)?,
            FileError::ExternalChange
        );
        let ContentCheck::Whole(expected) = stage.contents else {
            anyhow::bail!("missing staged file digest");
        };
        self.verify_digest(expected)?;
        self.confirm_path(path)?;
        Ok(self)
    }
}

#[derive(PartialEq, Eq)]
pub(super) struct Attributes {
    length: u64,
    modified: SystemTime,
    #[cfg(unix)]
    pub(super) mode: u32,
    #[cfg(unix)]
    changed: (i64, i64),
    #[cfg(windows)]
    changed: i64,
}

impl Attributes {
    pub(super) fn read(file: &File) -> Result<Self> {
        let metadata = file.metadata()?;
        Ok(Self {
            length: metadata.len(),
            modified: metadata.modified()?,
            #[cfg(unix)]
            mode: std::os::unix::fs::PermissionsExt::mode(&metadata.permissions()) & 0o777,
            #[cfg(unix)]
            changed: {
                use std::os::unix::fs::MetadataExt;
                (metadata.ctime(), metadata.ctime_nsec())
            },
            #[cfg(windows)]
            changed: prikk_ffi::change_time_of(file)?,
        })
    }

    // exFAT can return the modification time as the change time. Treat any
    // timestamp that fits its 10 ms resolution as potentially ambiguous.
    fn coarse(&self) -> bool {
        #[cfg(unix)]
        let nanos = self.changed.1;
        #[cfg(windows)]
        let nanos = (self.changed % 10_000_000) * 100;
        nanos % 10_000_000 == 0
    }
}

enum ContentCheck {
    Project {
        header: [u8; 32],
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        watch: super::watch::WriteWatch,
    },
    Whole([u8; 32]),
}

impl ContentCheck {
    fn whole(backend: &impl StorageBackend, length: u64) -> Result<Self> {
        Ok(Self::Whole(digest(backend, length)?))
    }

    fn project(
        _file: &File,
        backend: &impl StorageBackend,
        length: u64,
        whole_file: bool,
    ) -> Result<Self> {
        // Timestamps and the commit slots alone cannot exclude a same-tick
        // write to an existing page. Use a digest without a file watch.
        if !cfg!(any(target_os = "linux", target_os = "macos"))
            || whole_file
            || length < HEADER_PAGE
        {
            return Self::whole(backend, length);
        }
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        let Ok(watch) = super::watch::WriteWatch::start(_file) else {
            return Self::whole(backend, length);
        };
        // The first page contains both redb v3 commit slots and root checksums.
        Ok(Self::Project {
            header: digest(backend, HEADER_PAGE)?,
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            watch,
        })
    }

    fn check(&self, backend: impl StorageBackend, length: u64, changed: bool) -> Result<()> {
        match self {
            Self::Whole(expected) => {
                ensure!(
                    digest(&backend, length)? == *expected,
                    FileError::ExternalChange
                );
            }
            Self::Project {
                header,
                #[cfg(any(target_os = "linux", target_os = "macos"))]
                watch,
            } => {
                #[cfg(any(target_os = "linux", target_os = "macos"))]
                watch.check()?;
                // Two redb commits can have identical file sizes and timestamps.
                ensure!(
                    digest(&backend, HEADER_PAGE)? == *header,
                    FileError::ExternalChange
                );
                // Finder may have updated only the document's extended attributes.
                // Verify the committed pages before trusting the index.
                if changed {
                    let mut builder = redb::Database::builder();
                    builder.set_check_integrity_on_open(true);
                    let db = builder
                        .open_read_only_with_backend(backend)
                        .map_err(|_| FileError::ExternalChange)?;
                    db.close()?;
                }
            }
        }
        Ok(())
    }
}

const HEADER_PAGE: u64 = 4096;

#[cfg(test)]
thread_local! {
    pub(super) static DURING_DIGEST: std::cell::Cell<Option<Box<dyn FnOnce()>>> = const { std::cell::Cell::new(None) };
}

pub(super) fn digest(backend: &impl StorageBackend, length: u64) -> Result<[u8; 32]> {
    use sha2::{Digest, Sha256};
    let mut hash = Sha256::new();
    let mut buffer = vec![0; length.min(256 * 1024) as usize];
    let mut offset = 0;
    while offset < length {
        let count = (length - offset).min(buffer.len() as u64) as usize;
        let result = backend.read(offset, &mut buffer[..count]);
        // Windows enforces byte-range locks even on the first read, before
        // redb can report DatabaseAlreadyOpen.
        #[cfg(windows)]
        if let Err(redb::BackendError::Io(error)) = &result {
            const ERROR_LOCK_VIOLATION: i32 = 33;
            if error.raw_os_error() == Some(ERROR_LOCK_VIOLATION) {
                return Err(FileError::Busy.into());
            }
        }
        result?;
        #[cfg(test)]
        if let Some(callback) = DURING_DIGEST.take() {
            callback();
        }
        hash.update(&buffer[..count]);
        offset += count as u64;
    }
    Ok(hash.finalize().into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn check_same_tick_edit(coarse: bool, offset: u64) {
        use std::io::{Seek, SeekFrom};
        let mut file = tempfile::NamedTempFile::new().unwrap();
        let length = 2 * HEADER_PAGE;
        file.as_file().set_len(length).unwrap();
        let mut stamp = Stamp::read(file.path()).unwrap();
        let backend = FileBackend::new(file.as_file().try_clone().unwrap());
        stamp.contents = ContentCheck::project(file.as_file(), &backend, length, coarse).unwrap();
        drop(stamp.lock(file.path()).unwrap());

        file.seek(SeekFrom::Start(offset)).unwrap();
        file.write_all(b"other").unwrap();
        // Simulate both writes receiving exactly the same timestamps.
        stamp.attributes = Attributes::read(file.as_file()).unwrap();

        for _ in 0..2 {
            let error = stamp.lock(file.path()).err().unwrap();
            assert_eq!(FileError::from(error), FileError::ExternalChange);
        }
    }

    #[test]
    fn digest_detects_edits_with_identical_attributes() {
        check_same_tick_edit(true, HEADER_PAGE);
    }

    #[test]
    fn changed_commit_slots_are_detected_even_with_identical_timestamps() {
        check_same_tick_edit(false, 0);
    }

    #[test]
    fn detects_same_tick_edits_even_with_fine_timestamps() {
        check_same_tick_edit(false, HEADER_PAGE);
    }
}
