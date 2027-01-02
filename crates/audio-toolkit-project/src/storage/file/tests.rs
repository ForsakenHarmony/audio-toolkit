use super::super::stamp::DURING_DIGEST;
use super::*;
use crate::{ProjectData, ProjectFile, SaveOutcome};
use redb::ConcurrencyMode::{ExclusiveWriter, MultiWriter, SingleWriter};

fn swap_during_digest(replacement: PathBuf, path: PathBuf) {
    DURING_DIGEST.set(Some(Box::new(move || {
        std::fs::rename(replacement, path).unwrap()
    })));
}

// Skip the initial digest of the staged project.
fn during_destination_digest(edit: impl FnOnce() + 'static) {
    DURING_VERIFY.set(Some(Box::new(move || {
        DURING_DIGEST.set(Some(Box::new(edit)))
    })));
}

fn committed_stage(directory: &Path, previous: &Stamp) -> (Stage, crate::SnapshotId) {
    let (db, staged) = stage(directory, Some(previous)).unwrap();
    let project = ProjectData::default();
    super::super::commit(db, &project, &Default::default(), || Ok(false)).unwrap();
    (staged, project.id())
}

#[test]
#[cfg(unix)]
fn save_as_respects_restricted_permissions_during_verification() {
    use std::os::unix::fs::PermissionsExt;

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("project");
    std::fs::write(&path, "original").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    let previous = Stamp::whole_file(File::open(&path).unwrap()).unwrap();
    let (staged, expected) = committed_stage(directory.path(), &previous);
    let destination = path.clone();
    DURING_VERIFY.set(Some(Box::new(move || {
        std::fs::set_permissions(destination, std::fs::Permissions::from_mode(0o600)).unwrap();
    })));

    publish(staged, &path, Some(&previous), expected)
        .unwrap()
        .confirm(&path)
        .unwrap();

    assert_eq!(path.metadata().unwrap().permissions().mode() & 0o777, 0o600);
}

#[cfg(unix)]
fn edit_saved_rate(path: &Path) {
    use std::os::unix::fs::FileExt;
    // Keep the JSON valid and the snapshot ID unchanged, but invalidate its page checksum.
    let bytes = std::fs::read(path).unwrap();
    let rate = br#""rate_hz":48000"#;
    let offset = bytes.windows(rate.len()).position(|w| w == rate).unwrap() + rate.len() - 5;
    let editor = File::options().write(true).open(path).unwrap();
    editor.write_all_at(b"44100", offset as u64).unwrap();
}

#[test]
#[cfg(unix)]
fn damage_before_publication_preserves_the_original_file() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("project");
    std::fs::write(&path, "original").unwrap();
    let previous = Stamp::whole_file(File::open(&path).unwrap()).unwrap();

    for truncate in [true, false] {
        let (staged, expected) = committed_stage(directory.path(), &previous);
        if truncate {
            File::create(&staged.name.path).unwrap();
        } else {
            edit_saved_rate(&staged.name.path);
        }

        let result = publish(staged, &path, Some(&previous), expected);

        assert!(result.is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"original");
    }
}

fn full_save_destination(path: &Path, replace: bool) -> ProjectFile {
    if replace {
        std::fs::write(path, "original").unwrap();
        ProjectFile::replace(path).unwrap()
    } else {
        ProjectFile::new(path).unwrap()
    }
}

#[test]
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn an_edit_after_publication_stops_first_saves_and_replacements() {
    let snapshot = ProjectData::default().snapshot();
    for (replace, without_watch) in [(false, false), (true, false), (false, true), (true, true)] {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("project");
        let mut file = full_save_destination(&path, replace);
        let destination = path.clone();
        // A mapped edit can change the bytes without a watch notification.
        super::super::watch::FAIL_WATCH.set(without_watch);
        AFTER_PUBLISH.set(Some(Box::new(move || edit_saved_rate(&destination))));

        let report = file.save(&snapshot, || false);

        assert_eq!(
            report.outcome,
            SaveOutcome::Failed(FileError::ExternalChange)
        );
        assert!(ProjectFile::open(&path).is_err());
        let edited = std::fs::read(&path).unwrap();
        assert_eq!(
            file.save(&snapshot, || false).outcome,
            SaveOutcome::Failed(FileError::ExternalChange)
        );
        assert!(std::fs::read(&path).unwrap() == edited);
    }
}

#[test]
fn retry_after_failed_publication_check_requires_the_file_we_wrote() {
    let mut project = ProjectData::default();
    let older = project.snapshot();
    project.set_sample_rate(96_000).unwrap();
    let snapshot = project.snapshot();
    for replace in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("project");
        let moved = dir.path().join("moved");
        let mut file = full_save_destination(&path, replace);
        let destination = path.clone();
        let backup = moved.clone();
        AFTER_PUBLISH.set(Some(Box::new(move || {
            std::fs::rename(destination, backup).unwrap();
        })));

        let report = file.save(&snapshot, || false);

        assert_eq!(
            report.outcome,
            SaveOutcome::Failed(FileError::ExternalChange)
        );
        std::fs::rename(&moved, &path).unwrap();
        assert_eq!(ProjectFile::open(&path).unwrap().0.id(), snapshot.id());
        assert!(matches!(
            file.save(&older, || false).outcome,
            SaveOutcome::Failed(_)
        ));
        assert_eq!(file.save(&snapshot, || false).outcome, SaveOutcome::Saved);
    }
}

#[test]
fn staged_project_stays_locked_while_verifying_the_destination() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("project");
    std::fs::write(&path, "original").unwrap();
    let previous = Stamp::whole_file(File::open(&path).unwrap()).unwrap();
    let (staged, expected) = committed_stage(directory.path(), &previous);
    let name = staged.name.path.clone();

    during_destination_digest(move || {
        assert!(matches!(
            redb::Database::open(name),
            Err(redb::DatabaseError::DatabaseAlreadyOpen)
        ));
    });
    publish(staged, &path, Some(&previous), expected)
        .unwrap()
        .confirm(&path)
        .unwrap();

    assert!(DURING_DIGEST.take().is_none());
    redb::Database::open(&path).unwrap().close().unwrap();
}

#[test]
#[cfg(unix)]
fn a_damaged_staged_project_never_replaces_the_destination() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("project");
    std::fs::write(&path, "original").unwrap();
    let previous = Stamp::whole_file(File::open(&path).unwrap()).unwrap();

    for truncate in [true, false] {
        let (staged, expected) = committed_stage(directory.path(), &previous);
        let name = staged.name.path.clone();

        during_destination_digest(move || {
            use std::io::Write;
            let mut file = File::options()
                .write(true)
                .truncate(truncate)
                .open(name)
                .unwrap();
            file.write_all(b"edit").unwrap();
        });
        let result = publish(staged, &path, Some(&previous), expected);

        assert!(DURING_DIGEST.take().is_none());
        assert_eq!(
            FileError::from(result.err().unwrap()),
            FileError::ExternalChange
        );
        assert_eq!(std::fs::read(&path).unwrap(), b"original");
    }
}

#[test]
fn incremental_save_does_not_modify_a_file_displaced_during_verification() {
    use std::io::Read;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("project");
    let replacement = directory.path().join("other");
    let mut file = ProjectFile::new(&path).unwrap();
    let mut project = ProjectData::default();
    assert_eq!(
        file.save(&project.snapshot(), || false).outcome,
        SaveOutcome::Saved
    );
    file.stamp = Some(Stamp::whole_file(File::open(&path).unwrap()).unwrap());
    let mut original = File::open(&path).unwrap();
    let before = std::fs::read(&path).unwrap();
    std::fs::write(&replacement, "external").unwrap();
    project.set_sample_rate(96_000).unwrap();

    swap_during_digest(replacement, path.clone());
    let report = file.save(&project.snapshot(), || false);

    assert_eq!(
        report.outcome,
        SaveOutcome::Failed(FileError::ExternalChange)
    );
    assert_eq!(std::fs::read_to_string(path).unwrap(), "external");
    let mut after = Vec::new();
    original.read_to_end(&mut after).unwrap();
    assert!(after == before);
}

#[test]
#[cfg(unix)]
fn save_as_preserves_an_edit_to_already_verified_bytes() {
    use std::{io::Write, time::Duration};
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("project");
    std::fs::write(&path, vec![0; 512 * 1024]).unwrap();
    let mut file = ProjectFile::replace(&path).unwrap();
    let modified = path.metadata().unwrap().modified().unwrap();
    let destination = path.clone();

    let report = file.save(&ProjectData::default().snapshot(), || {
        during_destination_digest(move || {
            std::thread::sleep(Duration::from_millis(50));
            let mut editor = File::options().write(true).open(destination).unwrap();
            editor.write_all(b"edit").unwrap();
            editor.set_modified(modified).unwrap();
        });
        false
    });

    assert_eq!(
        report.outcome,
        SaveOutcome::Failed(FileError::ExternalChange)
    );
    assert_eq!(&std::fs::read(path).unwrap()[..4], b"edit");
}

#[test]
fn save_as_preserves_a_file_swapped_in_during_verification() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("project");
    let replacement = directory.path().join("other");
    std::fs::write(&path, "original").unwrap();
    std::fs::write(&replacement, "external").unwrap();
    let mut file = ProjectFile::replace(&path).unwrap();
    let snapshot = ProjectData::default().snapshot();

    let report = file.save(&snapshot, || {
        let replacement = replacement.clone();
        let destination = path.clone();
        during_destination_digest(move || std::fs::rename(replacement, destination).unwrap());
        false
    });

    assert!(!replacement.exists());
    assert_eq!(
        report.outcome,
        SaveOutcome::Failed(FileError::ExternalChange)
    );
    assert_eq!(std::fs::read_to_string(path).unwrap(), "external");
}

#[cfg(unix)]
#[test]
fn directory_sync_only_ignores_unsupported_operations() {
    for code in [libc::EINVAL, libc::ENOTSUP, libc::ENOTTY] {
        directory_sync_error(std::io::Error::from_raw_os_error(code)).unwrap();
    }

    let error = directory_sync_error(std::io::Error::from_raw_os_error(libc::EIO)).unwrap_err();
    assert_eq!(error.raw_os_error(), Some(libc::EIO));
}

#[test]
#[cfg(unix)]
fn descriptor_exhaustion_cleans_up_staging_and_reservations() {
    const CHILD: &str = "AUDIO_TOOLKIT_LIMIT_DESCRIPTORS";
    fn exhaust_descriptors() -> Vec<File> {
        let mut handles = Vec::new();
        while let Ok(handle) = File::open("/dev/null") {
            assert!(handles.len() < 64, "child descriptor limit was not applied");
            handles.push(handle);
        }
        handles
    }

    if std::env::var_os(CHILD).is_some() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("project");
        let mut file = ProjectFile::new(&path).unwrap();
        let staged = tempfile::NamedTempFile::new_in(dir.path())
            .unwrap()
            .into_temp_path();
        let mut project = ProjectData::default();
        let snapshot = project.snapshot();
        let mut handles = exhaust_descriptors();
        // Each attempt can create a file but cannot reopen it.
        handles.pop().unwrap();

        let report = file.save(&snapshot, || false);
        let result = publish_if_unsupported(
            tempfile::PathPersistError {
                error: std::io::ErrorKind::Unsupported.into(),
                path: staged,
            },
            &path,
        );
        drop(handles);

        assert!(matches!(report.outcome, SaveOutcome::Failed(_)));
        assert!(result.is_err());
        assert_eq!(dir.path().read_dir().unwrap().count(), 0);
        assert_eq!(file.save(&snapshot, || false).outcome, SaveOutcome::Saved);

        // A digest-only stamp frees no watch descriptors on refresh.
        // Run out after the incremental transaction has already opened.
        file.stamp = Some(Stamp::whole_file(File::open(&path).unwrap()).unwrap());
        project.set_sample_rate(96_000).unwrap();
        let current = project.snapshot();
        let mut held = Vec::new();
        let report = file.save(&current, || {
            held = exhaust_descriptors();
            false
        });
        drop(held);

        assert!(matches!(report.outcome, SaveOutcome::Failed(_)));
        assert_eq!(ProjectFile::open(&path).unwrap().0.id(), current.id());
        assert!(matches!(
            file.save(&snapshot, || false).outcome,
            SaveOutcome::Failed(_)
        ));
        assert_eq!(file.save(&current, || false).outcome, SaveOutcome::Saved);
        return;
    }

    let status = std::process::Command::new("sh")
        .args(["-c", r#"ulimit -n 64 && exec "$@""#, "sh"])
        .arg(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "storage::file::tests::descriptor_exhaustion_cleans_up_staging_and_reservations",
        ])
        .env(CHILD, "1")
        .status()
        .unwrap();
    assert!(status.success());
}

#[test]
fn failed_reservation_preserves_bytes_written_to_the_reserved_file() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("project");
    let reservation = File::create_new(&path).unwrap();
    let staged = tempfile::NamedTempFile::new_in(directory.path()).unwrap();
    std::fs::write(&path, "other contents").unwrap();

    let error = replace_reservation(staged.into_temp_path(), &path, reservation).unwrap_err();

    assert_eq!(FileError::from(error), FileError::ExternalChange);
    assert_eq!(std::fs::read_to_string(path).unwrap(), "other contents");
}

#[test]
fn failed_reservation_never_removes_a_replacement() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("project");
    let reservation = File::create_new(&path).unwrap();
    let staged = tempfile::NamedTempFile::new_in(directory.path()).unwrap();
    let other = directory.path().join("other");
    std::fs::write(&other, "other file").unwrap();
    std::fs::rename(other, &path).unwrap();

    let error = replace_reservation(staged.into_temp_path(), &path, reservation).unwrap_err();

    assert_eq!(FileError::from(error), FileError::ExternalChange);
    assert_eq!(std::fs::read_to_string(path).unwrap(), "other file");
}

#[test]
fn a_busy_reservation_leaves_the_name_available_for_retry() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("project");
    let reservation = File::create_new(&path).unwrap();
    let reader = publication_lock(&File::open(&path).unwrap()).unwrap();
    let staged = tempfile::NamedTempFile::new_in(directory.path()).unwrap();

    let error = replace_reservation(staged.into_temp_path(), &path, reservation).unwrap_err();
    drop(reader);

    assert_eq!(FileError::from(error), FileError::Busy);
    assert!(File::create_new(path).is_ok());
}

#[test]
fn exclusive_rename_fallback_publishes_once_without_overwriting() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("project");
    let publish = |bytes| {
        let staged = tempfile::NamedTempFile::new_in(directory.path()).unwrap();
        std::fs::write(staged.path(), bytes).unwrap();
        publish_if_unsupported(
            tempfile::PathPersistError {
                error: std::io::ErrorKind::Unsupported.into(),
                path: staged.into_temp_path(),
            },
            &path,
        )
    };

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        super::super::watch::FAIL_WATCH.set(true);
        let error = publish("first attempt").unwrap_err();

        assert!(error.to_string().contains("file watch limit"), "{error}");
        assert!(!path.try_exists().unwrap());
    }

    publish("saved").unwrap();
    let conflict = publish("other").unwrap_err();

    assert_eq!(FileError::from(conflict), FileError::ExternalChange);
    assert_eq!(std::fs::read_to_string(path).unwrap(), "saved");
}

#[test]
fn publishing_allows_readers_but_excludes_competing_writers() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("project");
    let mut file = ProjectFile::new(&path).unwrap();
    let snapshot = ProjectData::default().snapshot();
    assert_eq!(file.save(&snapshot, || false).outcome, SaveOutcome::Saved);
    let identity = File::open(&path).unwrap();

    let _lock = publication_lock(&identity).unwrap();

    assert_eq!(ProjectFile::open(&path).unwrap().0.id(), snapshot.id());
    for mode in [ExclusiveWriter, SingleWriter, MultiWriter] {
        let result = redb::Database::builder()
            .set_concurrency_mode(mode)
            .open(&path);
        assert!(
            matches!(result, Err(redb::DatabaseError::DatabaseAlreadyOpen)),
            "{mode:?} returned {result:?}"
        );
    }
}

#[test]
fn save_as_refuses_a_destination_with_an_idle_writer() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("project");
    let mut file = ProjectFile::new(&path).unwrap();
    let snapshot = ProjectData::default().snapshot();
    assert_eq!(file.save(&snapshot, || false).outcome, SaveOutcome::Saved);

    for mode in [ExclusiveWriter, SingleWriter, MultiWriter] {
        let mut replace = ProjectFile::replace(&path).unwrap();
        let writer = redb::Database::builder()
            .set_concurrency_mode(mode)
            .open(&path)
            .unwrap();

        let report = replace.save(&ProjectData::default().snapshot(), || false);

        assert_eq!(
            report.outcome,
            SaveOutcome::Failed(FileError::Busy),
            "{mode:?}"
        );
        writer.close().unwrap();
        assert_eq!(ProjectFile::open(&path).unwrap().0.id(), snapshot.id());
    }
}

#[test]
#[cfg(unix)]
fn a_missing_path_after_a_failed_commit_does_not_hide_the_io_error() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("project");
    let mut file = ProjectFile::new(&path).unwrap();
    let snapshot = ProjectData::default().snapshot();
    assert_eq!(file.save(&snapshot, || false).outcome, SaveOutcome::Saved);

    let report = file.save(&snapshot, || {
        let moved = directory.path().join("moved");
        FAIL_SYNC.set(Some(Box::new(move || {
            std::fs::rename(path, moved).unwrap()
        })));
        false
    });

    let SaveOutcome::Failed(FileError::Database(error)) = report.outcome else {
        panic!("expected a database error, got {:?}", report.outcome)
    };
    assert!(error.contains("simulated disk failure"), "{error}");
    assert_eq!(
        file.save(&snapshot, || false).outcome,
        SaveOutcome::Failed(FileError::ExternalChange)
    );
}

#[test]
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn a_new_file_can_skip_the_stage_watch_but_an_incremental_save_requires_a_watch() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project");
    let mut file = ProjectFile::new(&path).unwrap();
    let mut project = ProjectData::default();

    super::super::watch::FAIL_WATCH.set(true);
    assert_eq!(
        file.save(&project.snapshot(), || false).outcome,
        SaveOutcome::Saved
    );
    assert_eq!(ProjectFile::open(&path).unwrap().0.id(), project.id());
    let before = std::fs::read(&path).unwrap();
    project.set_sample_rate(96_000).unwrap();

    super::super::watch::FAIL_WATCH.set(true);
    let report = file.save(&project.snapshot(), || false);

    assert!(matches!(report.outcome, SaveOutcome::Failed(_)));
    assert!(std::fs::read(&path).unwrap() == before);
    assert_eq!(
        file.save(&project.snapshot(), || false).outcome,
        SaveOutcome::Saved
    );
    assert_eq!(ProjectFile::open(path).unwrap().0.id(), project.id());
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn assert_edit_blocks_first_write(edit: impl FnOnce(&File)) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project");
    let mut file = ProjectFile::new(&path).unwrap();
    let snapshot = ProjectData::default().snapshot();
    assert_eq!(file.save(&snapshot, || false).outcome, SaveOutcome::Saved);
    let lock = file.stamp.as_ref().unwrap().lock(&path).unwrap();
    let editor = File::options().write(true).open(&path).unwrap();

    edit(&editor);
    let edited = std::fs::read(&path).unwrap();
    let result = lock.backend.write(4096, b"database");

    assert!(result.is_err());
    assert!(std::fs::read(path).unwrap() == edited);
}

#[test]
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn truncation_after_verification_stops_the_first_database_write() {
    assert_edit_blocks_first_write(|editor| editor.set_len(0).unwrap());
    assert_edit_blocks_first_write(|editor| {
        let length = editor.metadata().unwrap().len();
        editor.set_len(0).unwrap();
        editor.set_len(length).unwrap();
    });
}

#[test]
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn writes_between_verification_and_the_first_database_write_stop_the_save() {
    use std::os::unix::fs::FileExt;

    assert_edit_blocks_first_write(|editor| editor.write_all_at(b"external", 4096).unwrap());
}

#[test]
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
fn an_edit_during_stamp_refresh_cannot_become_the_next_baseline() {
    use std::io::Write;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project");
    let mut file = ProjectFile::new(&path).unwrap();
    let mut project = ProjectData::default();
    assert_eq!(
        file.save(&project.snapshot(), || false).outcome,
        SaveOutcome::Saved
    );
    project.set_sample_rate(96_000).unwrap();
    let snapshot = project.snapshot();
    let destination = path.clone();

    let report = file.save(&snapshot, || {
        let edit = Box::new(move || {
            let mut writer = File::options().write(true).open(destination).unwrap();
            writer.write_all(b"external").unwrap();
        });
        #[cfg(windows)]
        AFTER_UNLOCK.set(Some(edit));
        #[cfg(unix)]
        DURING_DIGEST.set(Some(edit));
        false
    });

    for report in [report, file.save(&snapshot, || false)] {
        assert_eq!(
            report.outcome,
            SaveOutcome::Failed(FileError::ExternalChange)
        );
    }
    assert_eq!(&std::fs::read(path).unwrap()[..8], b"external");
}

#[test]
fn failed_path_check_after_commit_requires_verification_on_retry() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("project");
    let backup = directory.path().join("moved");
    let mut file = ProjectFile::new(&path).unwrap();
    let mut project = ProjectData::default();
    let old = project.snapshot();
    assert_eq!(file.save(&old, || false).outcome, SaveOutcome::Saved);
    project.set_sample_rate(96_000).unwrap();
    let current = project.snapshot();

    let report = file.save(&current, || {
        swap_during_digest(path.clone(), backup.clone());
        false
    });

    assert_eq!(
        report.outcome,
        SaveOutcome::Failed(FileError::ExternalChange)
    );
    std::fs::rename(backup, &path).unwrap();
    assert_eq!(ProjectFile::open(&path).unwrap().0.id(), current.id());
    let contents = std::fs::read(&path).unwrap();
    assert!(matches!(
        file.save(&old, || false).outcome,
        SaveOutcome::Failed(_)
    ));
    assert!(std::fs::read(&path).unwrap() == contents);
    assert_eq!(file.save(&current, || false).outcome, SaveOutcome::Saved);
    assert_eq!(ProjectFile::open(path).unwrap().0.id(), current.id());
}

#[test]
fn failed_commit_reports_the_io_error_and_allows_retry_after_repair() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("project");
    let mut file = ProjectFile::new(&path).unwrap();
    let mut project = ProjectData::default();
    let saved = project.snapshot();
    assert_eq!(file.save(&saved, || false).outcome, SaveOutcome::Saved);
    project.set_sample_rate(96_000).unwrap();

    let report = file.save(&project.snapshot(), || {
        FAIL_SYNC.set(Some(Box::new(|| {})));
        false
    });

    let SaveOutcome::Failed(error) = report.outcome else {
        panic!("commit should fail")
    };
    assert!(
        error.to_string().contains("simulated disk failure"),
        "{error}"
    );
    assert!(matches!(
        redb::ReadOnlyDatabase::open(&path),
        Err(redb::DatabaseError::RepairAborted)
    ));
    assert_eq!(ProjectFile::open(&path).unwrap().0.id(), saved.id());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = path.metadata().unwrap().permissions().mode() ^ 0o040;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
    }
    assert_eq!(
        file.save(&project.snapshot(), || false).outcome,
        SaveOutcome::Saved
    );
    assert_eq!(ProjectFile::open(&path).unwrap().0.id(), project.id());
}
