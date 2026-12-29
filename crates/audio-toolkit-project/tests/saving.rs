use audio_toolkit_project::*;
use std::{fs, process::Command};

#[test]
fn opening_a_project_during_an_incremental_save_reports_busy() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project");
    let mut file = ProjectFile::new(&path).unwrap();
    let snapshot = ProjectData::default().snapshot();
    assert_eq!(file.save(&snapshot, || false).outcome, SaveOutcome::Saved);

    let report = file.save(&snapshot, || {
        assert!(matches!(ProjectFile::open(&path), Err(FileError::Busy)));
        false
    });

    assert_eq!(report.outcome, SaveOutcome::Saved);
    assert_eq!(ProjectFile::open(path).unwrap().0.id(), snapshot.id());
}

#[test]
fn displacement_before_commit_preserves_the_previous_revision() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project");
    let backup = dir.path().join("backup");
    let mut file = ProjectFile::new(&path).unwrap();
    let mut project = ProjectData::default();
    let saved = project.snapshot();
    assert_eq!(file.save(&saved, || false).outcome, SaveOutcome::Saved);
    project.set_sample_rate(96_000).unwrap();

    let report = file.save(&project.snapshot(), || {
        fs::rename(&path, &backup).unwrap();
        fs::write(&path, "replacement").unwrap();
        false
    });

    assert_eq!(
        report.outcome,
        SaveOutcome::Failed(FileError::ExternalChange)
    );
    assert_eq!(fs::read_to_string(path).unwrap(), "replacement");
    assert_eq!(ProjectFile::open(backup).unwrap().0.id(), saved.id());
}

#[test]
#[cfg(unix)]
fn running_out_of_descriptors_during_staging_leaves_no_temporary_file() {
    const CHILD: &str = "AUDIO_TOOLKIT_LIMIT_DESCRIPTORS";
    if std::env::var_os(CHILD).is_some() {
        let dir = tempfile::tempdir().unwrap();
        let mut file = ProjectFile::new(dir.path().join("project")).unwrap();
        let snapshot = ProjectData::default().snapshot();
        let mut handles = Vec::new();
        while let Ok(handle) = fs::File::open("/dev/null") {
            assert!(handles.len() < 64, "child descriptor limit was not applied");
            handles.push(handle);
        }
        // Allow creation of the temporary file, but no second open.
        handles.pop().unwrap();

        let report = file.save(&snapshot, || false);
        drop(handles);

        assert!(matches!(report.outcome, SaveOutcome::Failed(_)));
        assert_eq!(dir.path().read_dir().unwrap().count(), 0);
        return;
    }

    let status = Command::new("sh")
        .args(["-c", r#"ulimit -n 64 && exec "$@""#, "sh"])
        .arg(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "running_out_of_descriptors_during_staging_leaves_no_temporary_file",
        ])
        .env(CHILD, "1")
        .status()
        .unwrap();
    assert!(status.success());
}

#[test]
fn a_replacement_at_the_staging_path_survives_publication_or_cancellation() {
    for cancel in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("project");
        let mut file = ProjectFile::new(&path).unwrap();
        let mut replacement = None;

        let report = file.save(&ProjectData::default().snapshot(), || {
            let temp = dir
                .path()
                .read_dir()
                .unwrap()
                .next()
                .unwrap()
                .unwrap()
                .path();
            fs::rename(&temp, dir.path().join("moved")).unwrap();
            fs::write(&temp, "somebody else's file").unwrap();
            replacement = Some(temp);
            cancel
        });

        assert!(!path.exists());
        assert_eq!(
            fs::read_to_string(replacement.unwrap()).unwrap(),
            "somebody else's file"
        );
        assert_eq!(
            report.outcome,
            if cancel {
                SaveOutcome::Cancelled
            } else {
                SaveOutcome::Failed(FileError::ExternalChange)
            }
        );
    }
}

#[cfg(unix)]
#[test]
fn metadata_alone_does_not_block_a_save() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project");
    let mut file = ProjectFile::new(&path).unwrap();
    let mut project = ProjectData::default();
    assert_eq!(
        file.save(&project.snapshot(), || false).outcome,
        SaveOutcome::Saved
    );
    project.set_sample_rate(96_000).unwrap();
    let mode = path.metadata().unwrap().permissions().mode() ^ 0o040;

    fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
    let report = file.save(&project.snapshot(), || false);

    assert_eq!(report.outcome, SaveOutcome::Saved);
    assert_eq!(ProjectFile::open(&path).unwrap().0.id(), project.id());
    assert_eq!(path.metadata().unwrap().permissions().mode(), mode);
}

#[test]
fn cancelling_a_save_keeps_the_last_revision_and_allows_retry() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project");
    let mut project = ProjectData::default();
    let mut file = ProjectFile::new(&path).unwrap();
    let first = project.snapshot();
    let check = |report: SaveReport, snapshot: &ProjectSnapshot| {
        assert_eq!(report.session, snapshot.session());
        assert_eq!(report.snapshot, snapshot.id());
        report.outcome
    };
    assert_eq!(
        check(file.save(&first, || true), &first),
        SaveOutcome::Cancelled
    );
    assert!(!path.exists());
    assert_eq!(
        check(file.save(&first, || false), &first),
        SaveOutcome::Saved
    );
    project.set_sample_rate(96_000).unwrap();
    let edited = project.snapshot();

    let report = file.save(&edited, || true);

    assert_eq!(check(report, &edited), SaveOutcome::Cancelled);
    assert_eq!(ProjectFile::open(&path).unwrap().0.id(), first.id());
    assert_eq!(
        check(file.save(&edited, || false), &edited),
        SaveOutcome::Saved
    );
    assert!(matches!(
        check(file.save(&first, || false), &first),
        SaveOutcome::Failed(_)
    ));
    assert_eq!(ProjectFile::open(&path).unwrap().0.id(), project.id());
}

#[test]
fn a_concurrent_writer_or_replaced_destination_cannot_receive_an_incremental_save() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project");
    let mut file = ProjectFile::new(&path).unwrap();
    let mut project = ProjectData::default();
    let original = project.snapshot();
    assert_eq!(file.save(&original, || false).outcome, SaveOutcome::Saved);
    project.set_sample_rate(88_200).unwrap();

    let writer = redb::Database::open(&path).unwrap();
    assert!(matches!(
        file.save(&project.snapshot(), || false).outcome,
        SaveOutcome::Failed(FileError::Busy)
    ));
    writer.close().unwrap();
    let (_, mut other) = ProjectFile::open(&path).unwrap();
    assert!(matches!(
        other.save(&project.snapshot(), || false).outcome,
        SaveOutcome::Failed(_)
    ));

    let (mut current, mut file) = ProjectFile::open(&path).unwrap();
    current.set_sample_rate(44_100).unwrap();
    let replacement = dir.path().join("replacement");
    fs::copy(&path, &replacement).unwrap();
    fs::rename(&replacement, &path).unwrap();
    assert!(matches!(
        file.save(&current.snapshot(), || false).outcome,
        SaveOutcome::Failed(FileError::ExternalChange)
    ));
    assert_eq!(ProjectFile::open(&path).unwrap().0.id(), original.id());
    assert_eq!(current.sample_rate(), 44_100);
}

#[test]
fn restoring_the_modification_time_does_not_hide_a_same_length_edit() {
    use std::{io::Write, time::Duration};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project");
    let mut file = ProjectFile::new(&path).unwrap();
    let snapshot = ProjectData::default().snapshot();
    assert_eq!(file.save(&snapshot, || false).outcome, SaveOutcome::Saved);
    let metadata = path.metadata().unwrap();
    let modified = metadata.modified().unwrap();
    // Let the filesystem clock tick before the external write.
    std::thread::sleep(Duration::from_millis(50));
    let mut editor = fs::File::options().write(true).open(&path).unwrap();
    editor.write_all(b"external").unwrap();
    editor.set_modified(modified).unwrap();
    drop(editor);
    assert_eq!(path.metadata().unwrap().modified().unwrap(), modified);
    assert_eq!(path.metadata().unwrap().len(), metadata.len());

    let report = file.save(&snapshot, || false);

    assert_eq!(
        report.outcome,
        SaveOutcome::Failed(FileError::ExternalChange)
    );
    assert!(fs::read(path).unwrap().starts_with(b"external"));
}

#[cfg(unix)]
#[test]
fn opening_a_pipe_does_not_wait_for_a_writer() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("pipe");
    assert!(Command::new("mkfifo")
        .arg(&path)
        .status()
        .unwrap()
        .success());
    let (send, receive) = std::sync::mpsc::channel();

    std::thread::scope(|scope| {
        scope.spawn(|| send.send(ProjectFile::open(&path).is_err()).unwrap());

        let result = receive.recv_timeout(std::time::Duration::from_secs(3));
        if result.is_err() {
            // Release a blocked reader so a regression fails instead of hanging.
            let _ = fs::File::options().read(true).write(true).open(&path);
        }
        assert_eq!(result, Ok(true));
    });
}

#[test]
fn first_save_does_not_overwrite_a_file_created_during_the_save() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project");
    let mut file = ProjectFile::new(&path).unwrap();

    let report = file.save(&ProjectData::default().snapshot(), || {
        fs::write(&path, "other file").unwrap();
        false
    });

    assert!(matches!(report.outcome, SaveOutcome::Failed(_)));
    assert_eq!(fs::read_to_string(path).unwrap(), "other file");
}

#[test]
fn interrupted_save_repairs_a_private_copy_until_the_next_explicit_save() {
    const CHILD: &str = "AUDIO_TOOLKIT_INTERRUPT_PROJECT";
    if let Some(path) = std::env::var_os(CHILD) {
        let (mut project, mut file) = ProjectFile::open(path).unwrap();
        project.set_sample_rate(96_000).unwrap();
        file.save(&project.snapshot(), || std::process::exit(53));
        panic!("save did not reach the commit boundary");
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project");
    let mut file = ProjectFile::new(&path).unwrap();
    let original = ProjectData::default().snapshot();
    assert_eq!(file.save(&original, || false).outcome, SaveOutcome::Saved);

    let status = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "interrupted_save_repairs_a_private_copy_until_the_next_explicit_save",
        ])
        .env(CHILD, &path)
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(53));
    let interrupted = fs::read(&path).unwrap();
    let (mut restored, mut file) = ProjectFile::open(&path).unwrap();

    assert_eq!(restored.id(), original.id());
    assert_eq!(fs::read(&path).unwrap(), interrupted);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = path.metadata().unwrap().permissions().mode() ^ 0o040;
        fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
    }
    restored.set_sample_rate(44_100).unwrap();
    assert_eq!(
        file.save(&restored.snapshot(), || false).outcome,
        SaveOutcome::Saved
    );
    assert_eq!(ProjectFile::open(&path).unwrap().0.sample_rate(), 44_100);
}

#[test]
fn replacing_an_existing_destination_requires_an_unchanged_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("existing");
    fs::write(&path, "original").unwrap();
    let snapshot = ProjectData::default().snapshot();
    let mut file = ProjectFile::replace(&path).unwrap();

    let report = file.save(&snapshot, || {
        fs::write(&path, "external edit").unwrap();
        false
    });

    assert!(matches!(report.outcome, SaveOutcome::Failed(_)));
    assert_eq!(fs::read_to_string(&path).unwrap(), "external edit");
    let mut file = ProjectFile::replace(&path).unwrap();
    assert_eq!(file.save(&snapshot, || false).outcome, SaveOutcome::Saved);
    assert_eq!(ProjectFile::open(&path).unwrap().0.id(), snapshot.id());
}

#[cfg(unix)]
#[test]
fn new_projects_follow_umask_and_replacement_preserves_permissions() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let ordinary = dir.path().join("regular");
    fs::write(&ordinary, []).unwrap();
    let path = dir.path().join("project");
    let snapshot = ProjectData::default().snapshot();
    let mut file = ProjectFile::new(&path).unwrap();

    assert_eq!(file.save(&snapshot, || false).outcome, SaveOutcome::Saved);

    assert_eq!(
        fs::metadata(&path).unwrap().permissions(),
        fs::metadata(ordinary).unwrap().permissions()
    );
    let mut replace = ProjectFile::replace(&path).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o664)).unwrap();
    assert_eq!(
        replace.save(&snapshot, || false).outcome,
        SaveOutcome::Saved
    );
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o664
    );
}

#[test]
fn diverged_sessions_report_distinct_saves_for_the_same_project_and_revision() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a");
    let copy = dir.path().join("b");
    let mut first = ProjectData::default();
    let mut a = ProjectFile::new(&path).unwrap();
    assert_eq!(
        a.save(&first.snapshot(), || false).outcome,
        SaveOutcome::Saved
    );
    fs::copy(&path, &copy).unwrap();
    let (mut second, mut b) = ProjectFile::open(&copy).unwrap();
    first.set_sample_rate(44_100).unwrap();
    second.set_sample_rate(96_000).unwrap();

    let one = a.save(&first.snapshot(), || false);
    let two = b.save(&second.snapshot(), || false);

    assert_eq!(one.outcome, SaveOutcome::Saved);
    assert_eq!(two.outcome, SaveOutcome::Saved);
    assert_eq!(one.snapshot, two.snapshot);
    assert_ne!(one, two);
}

#[test]
fn first_save_never_adopts_another_writers_revision() {
    use std::time::{Duration, Instant};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project");
    let mut first = ProjectFile::new(&path).unwrap();
    let mut project = ProjectData::default();

    std::thread::scope(|scope| {
        let writer = scope.spawn(|| {
            let deadline = Instant::now() + Duration::from_secs(10);
            loop {
                assert!(
                    Instant::now() < deadline,
                    "writer could not open the new project"
                );
                // On exFAT the name can be reserved before the project appears.
                if path.metadata().is_ok_and(|metadata| metadata.len() > 0) {
                    let (mut second, mut file) = ProjectFile::open(&path).unwrap();
                    second.set_sample_rate(96_000).unwrap();
                    match file.save(&second.snapshot(), || false).outcome {
                        SaveOutcome::Saved => break,
                        SaveOutcome::Failed(FileError::Busy) => (),
                        other => panic!("second writer failed: {other:?}"),
                    }
                }
                std::thread::yield_now();
            }
        });
        assert_eq!(
            first.save(&project.snapshot(), || false).outcome,
            SaveOutcome::Saved
        );
        writer.join().unwrap();
    });

    project.set_sample_rate(44_100).unwrap();
    assert_eq!(
        first.save(&project.snapshot(), || false).outcome,
        SaveOutcome::Failed(FileError::ExternalChange)
    );
    assert_eq!(ProjectFile::open(&path).unwrap().0.sample_rate(), 96_000);
}
