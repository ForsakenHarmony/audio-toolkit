use super::{
    stamp::{Attributes, Stamp},
    FileError,
};
use anyhow::{ensure, Result};
use redb::{backends::FileBackend, BackendError, ReadableDatabase, StorageBackend};
use std::{
    fs::File,
    ops::Bound::{self, Excluded, Included, Unbounded},
    path::{Path, PathBuf},
    sync::Arc,
};

// redb 5.0.1's mode bytes (src/db.rs). A separate read handle keeps
// writers out after the last write handle closes. Recheck on redb upgrades.
const WRITER_BYTE: u64 = 1 << 62;
const SHARED_WRITER_BYTE: u64 = WRITER_BYTE + 1;
const SHARED_READER_BYTE: u64 = WRITER_BYTE + 2;
const WHOLE_FILE_READER_BYTE: u64 = WRITER_BYTE + 3;

fn existing(result: std::io::Result<File>) -> Result<File> {
    match result {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(FileError::ExternalChange.into()),
        other => Ok(other?),
    }
}

pub(super) fn open_regular(path: &Path) -> Result<File> {
    let mut options = File::options();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        // A pipe would block before we could check the opened handle.
        options.custom_flags(libc::O_NONBLOCK | libc::O_NOCTTY);
    }
    let file = existing(options.read(true).open(path))?;
    ensure!(file.metadata()?.is_file(), "expected a regular file");
    Ok(file)
}

#[cfg(unix)]
fn same_inode(a: &std::fs::Metadata, b: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    (a.dev(), a.ino()) == (b.dev(), b.ino())
}

#[cfg(unix)]
pub(super) fn same_file(a: &File, b: &File) -> Result<bool> {
    Ok(same_inode(&a.metadata()?, &b.metadata()?))
}

#[cfg(windows)]
pub(super) fn same_file(a: &File, b: &File) -> Result<bool> {
    // ReFS requires the full 128-bit file ID.
    Ok(prikk_ffi::identity_of(a)? == prikk_ffi::identity_of(b)?)
}

impl Stamp {
    pub fn lock(&self, path: &Path) -> Result<WriteLock> {
        let file = existing(File::options().read(true).write(true).open(path))?;
        ensure!(same_file(&file, &self.identity)?, FileError::ExternalChange);
        #[cfg(not(windows))]
        let end = Unbounded;
        #[cfg(windows)]
        let (end, guard) = {
            // Windows finalizes the modification time on last writer close.
            let guard = File::open(path)?;
            ensure!(
                same_file(&guard, &self.identity)?,
                FileError::ExternalChange
            );
            let guard = FileBackend::new(guard);
            ensure!(
                guard.try_lock_range(Included(WRITER_BYTE), Included(WHOLE_FILE_READER_BYTE))?,
                FileError::Busy
            );
            (Excluded(WRITER_BYTE), guard)
        };
        let backend = Locked::acquire(file, end)?;
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        let backend = Locked {
            // A digest taken after staging would already include any
            // intervening edits to retained pages.
            watch: Some(Arc::new(super::watch::WriteWatch::start(&self.identity)?)),
            ..backend
        };
        let verified = self.check(path, Some(&backend))?;
        backend.check_writes()?;
        Ok(WriteLock {
            backend,
            verified,
            #[cfg(windows)]
            guard,
        })
    }
}

pub(super) struct WriteLock {
    pub backend: Locked,
    verified: Attributes,
    #[cfg(windows)]
    guard: FileBackend,
}

impl WriteLock {
    pub fn before_commit(
        &self,
        stamp: &Stamp,
        path: &Path,
        cancelled: impl FnOnce() -> bool,
    ) -> Result<bool> {
        #[cfg(unix)]
        let before = Attributes::read(&stamp.identity)?;
        let cancel = cancelled();
        #[cfg(unix)]
        ensure!(
            Attributes::read(&stamp.identity)? == before,
            FileError::ExternalChange
        );
        self.backend.check_writes()?;
        ensure!(owns_path(&stamp.identity, path), FileError::ExternalChange);
        Ok(cancel)
    }

    pub fn finish(self, stamp: &mut Stamp, path: &Path, failed: bool) -> Result<()> {
        // Windows updates mtime on last writer close. Capture the bytes
        // under the writer lock and verify them again under a read lock.
        #[cfg(windows)]
        let expected = super::stamp::digest(&self.backend, self.backend.len()?)?;
        #[cfg(windows)]
        {
            // Handle close alone can release byte-range locks asynchronously.
            self.backend.file.close()?;
            drop(self.backend);
        }
        #[cfg(all(test, windows))]
        if let Some(edit) = AFTER_UNLOCK.take() {
            edit();
        }
        #[cfg(windows)]
        ensure!(
            self.guard
                .try_lock_shared_range(Unbounded, Excluded(WRITER_BYTE))?,
            FileError::Busy
        );
        // Use the locked handle for the digest. A new descriptor might
        // be unavailable after commit, when we need the baseline for retry.
        #[cfg(windows)]
        let reader = &self.guard;
        #[cfg(not(windows))]
        let reader = &self.backend;
        let updated = Stamp::capture(stamp.identity.clone(), reader, failed)?;
        #[cfg(windows)]
        updated.verify_digest(expected)?;
        #[cfg(not(windows))]
        self.backend.check_writes()?;
        *stamp = updated;
        stamp.confirm_path(path)?;
        #[cfg(windows)]
        self.guard.close()?;
        Ok(())
    }
}

/// Keep the data locked across the stamp check, writable open and close.
/// redb's default exclusive writer needs no further locks on this backend.
#[derive(Debug, Clone)]
pub(super) struct Locked {
    file: Arc<FileBackend>,
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    watch: Option<Arc<super::watch::WriteWatch>>,
}

impl Locked {
    fn acquire(file: File, end: Bound<u64>) -> Result<Self> {
        let backend = FileBackend::new(file);
        ensure!(backend.try_lock_range(Unbounded, end)?, FileError::Busy);
        Ok(Self {
            file: Arc::new(backend),
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            watch: None,
        })
    }

    pub(super) fn check_writes(&self) -> Result<()> {
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        if let Some(watch) = &self.watch {
            watch.check()?;
        }
        Ok(())
    }

    fn modify(
        &self,
        operation: impl FnOnce() -> Result<(), BackendError>,
    ) -> Result<(), BackendError> {
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        if let Some(watch) = &self.watch {
            return watch.write(operation);
        }
        operation()
    }
}

#[cfg(test)]
thread_local! {
    #[cfg(windows)]
    static AFTER_UNLOCK: std::cell::Cell<Option<Box<dyn FnOnce()>>> = const { std::cell::Cell::new(None) };
    static FAIL_SYNC: std::cell::Cell<Option<Box<dyn FnOnce()>>> = const { std::cell::Cell::new(None) };
    static DURING_VERIFY: std::cell::Cell<Option<Box<dyn FnOnce()>>> = const { std::cell::Cell::new(None) };
    static AFTER_PUBLISH: std::cell::Cell<Option<Box<dyn FnOnce()>>> = const { std::cell::Cell::new(None) };
}

impl StorageBackend for Locked {
    fn len(&self) -> Result<u64, BackendError> {
        self.file.len()
    }
    fn read(&self, offset: u64, out: &mut [u8]) -> Result<(), BackendError> {
        self.file.read(offset, out)
    }
    fn set_len(&self, len: u64) -> Result<(), BackendError> {
        self.modify(|| self.file.set_len(len))
    }
    fn sync_data(&self) -> Result<(), BackendError> {
        #[cfg(test)]
        if let Some(on_failure) = FAIL_SYNC.take() {
            on_failure();
            return Err(std::io::Error::other("simulated disk failure").into());
        }
        self.file.sync_data()
    }
    fn write(&self, offset: u64, data: &[u8]) -> Result<(), BackendError> {
        self.modify(|| self.file.write(offset, data))
    }
}

pub(super) struct Stage {
    temp: tempfile::NamedTempFile,
    name: StagedPath,
    guard: FileBackend,
    #[cfg(windows)]
    writer: Arc<FileBackend>,
}

impl Stage {
    pub fn owns_path(&self) -> bool {
        owns_path(&self.name.identity, &self.name.path)
    }
}

/// A temporary name can be reused while a save is in progress. Only clean
/// up the file we created, including when a save fails or is cancelled.
struct StagedPath {
    path: PathBuf,
    identity: File,
}

#[cfg(unix)]
fn owns_path(identity: &File, path: &Path) -> bool {
    // Cleanup must work even when no more descriptors are available.
    match (identity.metadata(), path.symlink_metadata()) {
        (Ok(original), Ok(current)) => same_inode(&original, &current),
        _ => false,
    }
}

#[cfg(windows)]
fn owns_path(identity: &File, path: &Path) -> bool {
    if path.is_symlink() {
        return false;
    }
    open_regular(path)
        .and_then(|file| same_file(&file, identity))
        .unwrap_or(false)
}

impl StagedPath {
    fn new(temp: &tempfile::NamedTempFile) -> Result<Self> {
        let identity = open_regular(temp.path())?;
        ensure!(
            same_file(temp.as_file(), &identity)?,
            FileError::ExternalChange
        );
        Ok(Self {
            path: temp.path().to_owned(),
            identity,
        })
    }

    // The publication watch starts after close. Check pages written before
    // then and require the intended revision, without repairing a bad stage.
    fn verify(&self, expected: crate::SnapshotId) -> Result<()> {
        let file = open_regular(&self.path)?;
        ensure!(same_file(&file, &self.identity)?, FileError::ExternalChange);
        let db = redb::Database::builder()
            .set_check_integrity_on_open(true)
            .open_read_only_with_backend(FileBackend::new(file))?;
        let saved = super::manifest::snapshot(&db.begin_read()?)?;
        #[cfg(test)]
        if let Some(callback) = DURING_VERIFY.take() {
            callback();
        }
        db.close()?;
        ensure!(saved == expected, FileError::ExternalChange);
        Ok(())
    }
}

fn remove_if_owned(identity: &File, path: &Path) {
    if owns_path(identity, path) {
        let _ = std::fs::remove_file(path);
    }
}

impl Drop for StagedPath {
    fn drop(&mut self) {
        remove_if_owned(&self.identity, &self.path);
    }
}

pub(super) fn stage(directory: &Path, previous: Option<&Stamp>) -> Result<(redb::Database, Stage)> {
    let mut temp = if cfg!(unix) && previous.is_some() {
        tempfile::NamedTempFile::new_in(directory)?
    } else {
        // A regular file follows the umask and has no Windows temporary attribute.
        tempfile::Builder::new().make_in(directory, |path| File::create_new(path))?
    };
    temp.disable_cleanup(true);
    let name =
        StagedPath::new(&temp).inspect_err(|_| remove_if_owned(temp.as_file(), temp.path()))?;
    let guard = publication_lock(&name.identity)?;
    let backend = Locked::acquire(temp.as_file().try_clone()?, Excluded(WRITER_BYTE))?;
    // Exclude existing shared-mode handles until the staged database closes.
    ensure!(
        backend
            .file
            .try_lock_range(Included(SHARED_WRITER_BYTE), Included(SHARED_READER_BYTE))?,
        FileError::Busy
    );
    ensure!(backend.len()? == 0, FileError::ExternalChange);
    #[cfg(windows)]
    let writer = backend.file.clone();
    let db = redb::Database::builder().create_with_backend(backend)?;
    Ok((
        db,
        Stage {
            temp,
            name,
            guard,
            #[cfg(windows)]
            writer,
        },
    ))
}

/// Retain the verified stage until the destination has been checked.
/// A failed confirmation can only be retried against these exact bytes.
pub(super) struct Published {
    pub baseline: Stamp,
    guard: FileBackend,
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    watch: Option<super::watch::WriteWatch>,
}

impl Published {
    pub fn confirm(&self, path: &Path) -> Result<Stamp> {
        let stamp = Stamp::read(path)?.confirm(&self.baseline, path)?;
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        if let Some(watch) = &self.watch {
            watch.check()?;
        }
        self.guard.close()?;
        Ok(stamp)
    }
}

pub(super) fn publish(
    stage: Stage,
    path: &Path,
    previous: Option<&Stamp>,
    expected: crate::SnapshotId,
) -> Result<Published> {
    #[cfg(windows)]
    {
        stage.writer.close()?;
        drop(stage.writer);
    }
    let Stage {
        temp, name, guard, ..
    } = stage;
    // The staged file stays locked and we check its digest before and after
    // the rename. Its watch is optional so Save As to a new name still works
    // at the watch limit. Stamp::lock requires a watch on an existing target.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    let watch = super::watch::WriteWatch::start(&name.identity).ok();
    ensure!(
        owns_path(&name.identity, &name.path),
        FileError::ExternalChange
    );
    #[cfg(unix)]
    let verified = Attributes::read(&name.identity)?;
    temp.as_file().sync_all()?;
    let temp = temp.into_temp_path();
    #[cfg(windows)]
    ensure!(
        guard.try_lock_shared_range(Unbounded, Excluded(WRITER_BYTE))?,
        FileError::Busy
    );
    // Mapped writes can bypass both file watches and byte-range locks.
    // Use a separate handle so retaining the digest never retains the lock.
    let baseline = Stamp::whole_file(open_regular(&name.path)?)?;
    ensure!(
        same_file(&baseline.identity, &name.identity)?,
        FileError::ExternalChange
    );
    name.verify(expected)?;
    let lock = previous.map(|stamp| stamp.lock(path)).transpose()?;

    #[cfg(unix)]
    ensure!(
        Attributes::read(&name.identity)? == verified,
        FileError::ExternalChange
    );
    #[cfg(unix)]
    if let Some(lock) = &lock {
        // Keep the stage private until verification finishes. The final
        // destination check also compares the mode we copied under lock.
        use std::os::unix::fs::PermissionsExt;
        let mode = lock.verified.mode;
        if name.identity.metadata()?.permissions().mode() & 0o7777 != mode {
            name.identity
                .set_permissions(std::fs::Permissions::from_mode(mode))?;
            name.identity.sync_all()?;
        }
    }
    baseline.check(&name.path, None)?;
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    if let Some(watch) = &watch {
        watch.check()?;
    }
    if let (Some(stamp), Some(lock)) = (previous, lock) {
        replace(temp, path, stamp, &lock)?;
    } else if let Err(error) = temp.persist_noclobber(path) {
        publish_if_unsupported(error, path)?;
    }
    #[cfg(test)]
    if let Some(edit) = AFTER_PUBLISH.take() {
        edit();
    }
    Ok(Published {
        baseline,
        guard,
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        watch,
    })
}

fn replace(
    mut temp: tempfile::TempPath,
    path: &Path,
    stamp: &Stamp,
    lock: &WriteLock,
) -> Result<()> {
    stamp.recheck(path, &lock.verified)?;
    lock.backend.check_writes()?;
    // std also supports replacing an open file on Windows via FileRenameInfoEx.
    std::fs::rename(&temp, path)?;
    temp.disable_cleanup(true);
    Ok(())
}

fn publish_if_unsupported(error: tempfile::PathPersistError, path: &Path) -> Result<()> {
    use std::io::ErrorKind;
    match error.error.kind() {
        ErrorKind::AlreadyExists => return Err(FileError::ExternalChange.into()),
        ErrorKind::Unsupported => (),
        ErrorKind::PermissionDenied if cfg!(unix) => (),
        _ => return Err(error.into()),
    }

    // macOS exFAT supports neither exclusive rename nor hard links. Reserve
    // the name exclusively, then replace only our own empty file.
    let reservation = match File::create_new(path) {
        Err(e) if e.kind() == ErrorKind::AlreadyExists => {
            return Err(FileError::ExternalChange.into())
        }
        other => other?,
    };
    replace_reservation(error.path, path, reservation)
}

fn replace_reservation(temp: tempfile::TempPath, path: &Path, reservation: File) -> Result<()> {
    // Keep the original handle for cleanup even if creating the stamp fails.
    let result = (|| {
        let stamp = Stamp::whole_file(reservation.try_clone()?)?;
        ensure!(stamp.is_empty(), FileError::ExternalChange);
        let lock = stamp.lock(path)?;
        replace(temp, path, &stamp, &lock)
    })();
    if result.is_err() && reservation.metadata().is_ok_and(|m| m.len() == 0) {
        remove_if_owned(&reservation, path);
    }
    result
}

#[cfg(unix)]
pub(super) fn sync_directory(path: &Path) -> std::io::Result<()> {
    File::open(path)?.sync_all().or_else(directory_sync_error)
}

#[cfg(unix)]
fn directory_sync_error(error: std::io::Error) -> std::io::Result<()> {
    match error.raw_os_error() {
        Some(libc::EINVAL | libc::ENOTSUP | libc::ENOTTY) => Ok(()),
        _ if error.kind() == std::io::ErrorKind::Unsupported => Ok(()),
        _ => Err(error),
    }
}

fn publication_lock(identity: &File) -> Result<FileBackend> {
    // SingleWriter requires the writer byte exclusively. MultiWriter
    // checks for a whole-file reader. Leave the shared writer byte free
    // so readers can open the finished project as soon as it appears.
    let published = FileBackend::new(identity.try_clone()?);
    for byte in [WRITER_BYTE, WHOLE_FILE_READER_BYTE] {
        ensure!(
            published.try_lock_shared_range(Included(byte), Included(byte))?,
            FileError::Busy
        );
    }
    Ok(published)
}

#[cfg(test)]
mod tests;
