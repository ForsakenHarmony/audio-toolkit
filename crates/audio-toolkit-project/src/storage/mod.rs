//! Version 1 of the single-file format described in ADR 0007.
mod arrays;
mod error;
mod file;
mod manifest;
mod recording;
mod stamp;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod watch;

use crate::{ProjectData, ProjectSnapshot, SaveOutcome, SaveReport, SnapshotId};
use anyhow::{ensure, Context, Result};
pub use error::FileError;
use manifest::Index;
use redb::{
    backends::FileBackend, Database, DatabaseError, Durability, ReadableDatabase, TableDefinition,
};
use stamp::Stamp;
use std::path::{Path, PathBuf};

const MANIFEST: TableDefinition<&str, &[u8]> = TableDefinition::new("manifest");

/// A save destination and the last revision this editing session wrote or opened.
///
/// The filesystem must support file locking and durable file sync. Replacements
/// and retries verify the whole file. Full saves verify the staged database
/// before publishing it. Routine saves scan the file on Windows and when
/// change times are coarse. On macOS and Linux, saving over an existing
/// file requires a file watch. If one is unavailable, save to a new name.
/// Replacing an existing destination requires support for renaming over an
/// open file. If the volume rejects that operation, save to a new name.
pub struct ProjectFile {
    path: PathBuf,
    stamp: Option<Stamp>,
    session: Option<(uuid::Uuid, u64)>,
    mode: SaveMode,
}

enum SaveMode {
    Full,
    Incremental(Index),
    VerifyBeforeRetry(SnapshotId),
}

impl ProjectFile {
    /// Prepare a first save or Save As. Never overwrite an existing destination.
    pub fn new(path: impl AsRef<Path>) -> Result<Self> {
        let path = std::path::absolute(path)?;
        ensure!(!path.try_exists()?, "destination already exists");
        Ok(Self {
            path,
            stamp: None,
            session: None,
            mode: SaveMode::Full,
        })
    }

    /// Prepare a Save As that may replace this specific destination after confirmation.
    pub fn replace(path: impl AsRef<Path>) -> Result<Self> {
        let path = std::path::absolute(path)?;
        ensure!(!path.is_symlink(), "cannot replace a symbolic link");
        let stamp = Stamp::whole_file(file::open_regular(&path)?)?;
        Ok(Self {
            path,
            stamp: Some(stamp),
            session: None,
            mode: SaveMode::Full,
        })
    }

    /// The caller can replace its current project once the entire file has passed validation.
    pub fn open(path: impl AsRef<Path>) -> Result<(ProjectData, Self), FileError> {
        Self::read_path(path.as_ref()).map_err(FileError::from)
    }

    fn read_path(path: &Path) -> Result<(ProjectData, Self)> {
        let path = std::fs::canonicalize(path)?;
        let mut stamp = Stamp::read(&path)?;
        let ((project, index), repaired) = checked_read(&path, &mut stamp, manifest::load)?;
        let mode = if repaired {
            SaveMode::Full
        } else {
            SaveMode::Incremental(index)
        };
        let session = Some((project.origin, project.id.revision));
        Ok((
            project,
            Self {
                path,
                stamp: Some(stamp),
                session,
                mode,
            },
        ))
    }

    /// Check cancellation after staging the arrays and before committing the revision.
    pub fn save(
        &mut self,
        snapshot: &ProjectSnapshot,
        cancelled: impl FnOnce() -> bool,
    ) -> SaveReport {
        let outcome = match self.write(&snapshot.0, cancelled) {
            Ok(Some(index)) => {
                self.mode = SaveMode::Incremental(index);
                self.session = Some((snapshot.0.origin, snapshot.id().revision));
                SaveOutcome::Saved
            }
            Ok(None) => SaveOutcome::Cancelled,
            Err(error) => SaveOutcome::Failed(error.into()),
        };
        snapshot.report(outcome)
    }

    fn write(
        &mut self,
        project: &ProjectData,
        cancelled: impl FnOnce() -> bool,
    ) -> Result<Option<Index>> {
        if let Some((origin, revision)) = &self.session {
            ensure!(
                *origin == project.origin && project.id.revision >= *revision,
                "snapshot belongs to another session or an older revision"
            );
        }
        if let (Some(stamp), SaveMode::VerifyBeforeRetry(attempted)) = (&mut self.stamp, &self.mode)
        {
            // A failed commit or close can leave either revision on disk. Wait
            // until retry because a full disk may prevent even a private copy.
            stamp.check(&self.path, None)?;
            let (saved, _) = checked_read(&self.path, stamp, manifest::snapshot)?;
            ensure!(
                saved.project == project.id.project
                    && (self.session == Some((project.origin, saved.revision))
                        || saved == *attempted),
                FileError::ExternalChange
            );
            ensure!(
                project.id.revision >= saved.revision,
                "snapshot predates the saved revision"
            );
            self.session = Some((project.origin, saved.revision));
            self.mode = SaveMode::Full;
        }
        if let (Some(stamp), SaveMode::Incremental(index)) = (&mut self.stamp, &self.mode) {
            let lock = stamp.lock(&self.path)?;
            let result = Database::builder()
                .create_with_backend(lock.backend.clone())
                .map_err(anyhow::Error::from)
                .and_then(|db| {
                    commit(db, project, index, || {
                        lock.before_commit(stamp, &self.path, cancelled)
                    })
                });

            // redb wraps a blocked write in an I/O error. Preserve the
            // conflict so file commands can offer Save As.
            let result = lock.backend.check_writes().and(result);
            if let Err(error) = &result {
                self.mode = SaveMode::VerifyBeforeRetry(project.id);
                // Never adopt an external edit as the baseline for a retry.
                if matches!(
                    error.downcast_ref::<FileError>(),
                    Some(FileError::ExternalChange)
                ) {
                    return result;
                }
            }
            if let Err(error) = lock.finish(stamp, &self.path, result.is_err()) {
                self.mode = SaveMode::VerifyBeforeRetry(project.id);
                return result.and(Err(error));
            }
            return result;
        }

        let parent = self.path.parent().context("missing parent directory")?;
        let (db, stage) = file::stage(parent, self.stamp.as_ref())?;
        let Some(index) = commit(db, project, &Index::default(), || {
            let cancel = cancelled();
            ensure!(cancel || stage.owns_path(), FileError::ExternalChange);
            Ok(cancel)
        })?
        else {
            return Ok(None);
        };
        let published = file::publish(stage, &self.path, self.stamp.as_ref(), project.id)?;
        self.session = Some((project.origin, project.id.revision));
        match published.confirm(&self.path) {
            Ok(stamp) => self.stamp = Some(stamp),
            Err(error) => {
                self.stamp = Some(published.baseline);
                self.mode = SaveMode::VerifyBeforeRetry(project.id);
                return Err(error);
            }
        }
        #[cfg(unix)]
        file::sync_directory(parent)?;
        Ok(Some(index))
    }
}

fn checked_read<T>(
    path: &Path,
    stamp: &mut Stamp,
    read: impl FnOnce(&redb::ReadTransaction) -> Result<T>,
) -> Result<(T, bool)> {
    let mut builder = Database::builder();
    builder.set_check_integrity_on_open(true);
    let backend = FileBackend::new(stamp.open_current(path)?);
    let result = match builder.open_read_only_with_backend(backend) {
        Ok(db) => {
            let value = read(&db.begin_read()?)?;
            db.close()?;
            (value, false)
        }
        Err(DatabaseError::RepairAborted) => {
            let mut copy = tempfile::tempfile()?;
            std::io::copy(&mut stamp.open_current(path)?, &mut copy)?;
            stamp.remember_before_repair(&copy)?;
            let db = builder.create_with_backend(FileBackend::new(copy))?;
            let value = read(&db.begin_read()?)?;
            db.close()?;
            (value, true)
        }
        Err(error) => return Err(error.into()),
    };
    stamp.check(path, None)?;
    Ok(result)
}

fn commit(
    db: Database,
    project: &ProjectData,
    index: &Index,
    before_commit: impl FnOnce() -> Result<bool>,
) -> Result<Option<Index>> {
    let result = write_transaction(&db, project, index, before_commit);
    let closed = db.close();
    let saved = result?;
    closed?;
    Ok(saved)
}

fn write_transaction(
    db: &Database,
    project: &ProjectData,
    index: &Index,
    before_commit: impl FnOnce() -> Result<bool>,
) -> Result<Option<Index>> {
    let mut tx = db.begin_write()?;
    tx.set_durability(Durability::Immediate)?;
    tx.set_quick_repair(true);
    let (json, next) = index.save(
        project,
        &mut arrays::Writer {
            table: tx.open_table(arrays::TABLE)?,
            next_id: index.next_id,
        },
    )?;
    tx.open_table(MANIFEST)?
        .insert("manifest", json.as_slice())?;
    match before_commit() {
        Ok(false) => {
            tx.commit()?;
            Ok(Some(next))
        }
        other => {
            tx.abort()?;
            other.map(|_| None)
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::PermissionsExt};

    #[test]
    fn metadata_changes_while_loading_do_not_invalidate_the_project() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("project");
        let mut file = ProjectFile::new(&path).unwrap();
        let snapshot = ProjectData::default().snapshot();
        assert_eq!(file.save(&snapshot, || false).outcome, SaveOutcome::Saved);
        let mut stamp = Stamp::read(&path).unwrap();

        let (saved, _) = checked_read(&path, &mut stamp, |tx| {
            let mode = path.metadata()?.permissions().mode() ^ 0o040;
            fs::set_permissions(&path, fs::Permissions::from_mode(mode))?;
            manifest::snapshot(tx)
        })
        .unwrap();

        assert_eq!(saved, snapshot.id());
    }
}
