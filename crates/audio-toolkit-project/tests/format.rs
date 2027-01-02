use audio_toolkit_analysis::{AnalysisError, TransferEstimate};
use audio_toolkit_project::*;
use flate2::read::GzDecoder;
use redb::{Database, ReadableDatabase, TableDefinition};
use serde_json::json;
use std::{fs, path::Path, sync::Arc, time::Duration};
use tempfile::{NamedTempFile, TempPath};

mod support;
const ARRAYS: TableDefinition<u64, &[u8]> = TableDefinition::new("arrays");
const LINE: MeasurementId = MeasurementId(0);

// A 100 Hz fake sweep in all three analysis states, calibration, two aligned
// inputs and an average, saved with redb 5.0.1.
// Compress only the test artifact to avoid checking in unused database pages.
fn fixture() -> TempPath {
    let mut file = NamedTempFile::new().unwrap();
    let mut bytes = GzDecoder::new(&include_bytes!("fixtures/v1.redb.gz")[..]);
    std::io::copy(&mut bytes, &mut file).unwrap();
    file.into_temp_path()
}

#[test]
fn version_one_routing_uses_the_project_rate() {
    let path = fixture();
    support::edit_manifest(&path, |manifest| {
        manifest["routing"] = json!({
            "host": "CoreAudio",
            "input": {"device_id": "mic-42", "device_name": "USB mic", "channel": 1},
            "output": {"device_id": "dac-7", "device_name": "Speakers", "channel": 3}
        });
    });

    let (project, _) = ProjectFile::open(&path).unwrap();

    assert_eq!(
        project.routing(),
        Some(&AudioRouting {
            host: "CoreAudio".into(),
            rate_hz: 48_000,
            input: Some(RoutedChannel {
                device_id: "mic-42".into(),
                device_name: "USB mic".into(),
                channel: 1,
            }),
            output: Some(RoutedChannel {
                device_id: "dac-7".into(),
                device_name: "Speakers".into(),
                channel: 3,
            }),
        })
    );
    assert_eq!(project.sweep_audio(LINE).unwrap().config().rate_hz, 100);
}

#[test]
fn version_one_restores_direct_sources_timing_and_exact_bits() {
    let file = fixture();

    let (original, _) = ProjectFile::open(&file).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let copy = dir.path().join("copy");
    let mut destination = ProjectFile::new(&copy).unwrap();

    let report = destination.save(&original.snapshot(), || false);

    assert_eq!(report.outcome, SaveOutcome::Saved);
    let (project, _) = ProjectFile::open(&copy).unwrap();
    assert_eq!(project.id(), original.id());

    assert_eq!(project.id().revision, 10);
    let pending = project.sweep(MeasurementId(3)).unwrap();
    assert!(matches!(pending.analysis, Analysis::Pending));
    assert_eq!(pending.settings.max_fft_points, u64::MAX);
    assert_eq!(pending.recording, project.sweep(LINE).unwrap().recording);
    let calibration = pending.original_calibration.as_ref().unwrap();
    assert_eq!(calibration.name, "mic.txt");
    assert_eq!(calibration.contents, "1000 -0.5\n");
    let failed = project.sweep(MeasurementId(4)).unwrap();
    assert_eq!(failed.settings.max_fft_points, 1);
    assert!(matches!(
        failed.analysis,
        Analysis::Failed(AnalysisError::FftLimit { required: 1024 })
    ));
    let first = project.measurements().next().unwrap();
    let Source::Average(sources) = &first.source else {
        panic!()
    };
    assert_eq!(*sources, [MeasurementId(1), LINE]);
    let Source::Live {
        recording,
        measurement,
        reference,
    } = project.measurement(sources[0]).unwrap().source
    else {
        panic!()
    };
    assert_eq!((measurement, reference), (3, 1));
    let Recording::Inputs(audio) = project.recording(recording).unwrap() else {
        panic!()
    };
    let Recording::Inputs(before) = original.recording(recording).unwrap() else {
        panic!()
    };
    assert_eq!(audio.host(), before.host());
    assert_eq!(audio.device(), before.device());
    assert_eq!(audio.stream(), before.stream());
    assert_eq!(audio.inputs().len(), before.inputs().len());
    for (input, saved) in before.inputs().iter().zip(audio.inputs()) {
        assert_eq!(input.channel, saved.channel);
        assert_eq!(input.reached_full_scale, saved.reached_full_scale);
        assert_eq!(input.truncated, saved.truncated);
        assert!(input
            .samples
            .iter()
            .map(|x| x.to_bits())
            .eq(saved.samples.iter().map(|x| x.to_bits())));
    }
    assert_eq!(
        audio.stream().first_sample_time,
        Some(Duration::new(8, 123456789))
    );
    assert_eq!(audio.inputs()[0].samples[0].to_bits(), (-0.0f32).to_bits());
    assert_eq!(audio.inputs()[1].samples[1].to_bits(), 0x7fc00042);
    let result = project.sweep(LINE).unwrap().result().unwrap();
    assert_eq!(result.transfer_function().len(), 256);
    let TransferEstimate::Measured(ratio) = result.transfer_function()[0].estimate else {
        panic!()
    };
    assert_eq!(ratio.re.to_bits(), (-0.4034237767718995_f64).to_bits());
    assert_eq!(ratio.im.to_bits(), 0.29537985092943725_f64.to_bits());
    assert_eq!(result.impulse_peak().unwrap().seconds, 0.03);
}

#[cfg(unix)]
#[test]
fn a_write_to_retained_samples_before_commit_prevents_success() {
    use std::os::unix::fs::FileExt;

    let path = fixture();
    let (mut project, mut file) = ProjectFile::open(&path).unwrap();
    project.rename(LINE, Some("Changed".into())).unwrap();
    let snapshot = project.snapshot();
    let bytes = fs::read(&path).unwrap();
    let sample = 0x7fc00042_u32.to_le_bytes();
    let offset = bytes
        .windows(sample.len())
        .position(|w| w == sample)
        .unwrap();
    assert!(offset >= 4096);

    let report = file.save(&snapshot, || {
        let editor = fs::File::options().write(true).open(&path).unwrap();
        editor
            .write_all_at(&[sample[0] ^ 1], offset as u64)
            .unwrap();
        false
    });

    assert_eq!(
        report.outcome,
        SaveOutcome::Failed(FileError::ExternalChange)
    );
    assert_ne!(file.save(&snapshot, || false).outcome, SaveOutcome::Saved);
}

#[test]
fn matching_header_and_modification_time_do_not_hide_damaged_pages() {
    use std::io::{Seek, SeekFrom, Write};

    let path = fixture();
    let (project, mut file) = ProjectFile::open(&path).unwrap();
    let modified = path.metadata().unwrap().modified().unwrap();
    let mut bytes = fs::read(&path).unwrap();
    let offset = bytes
        .windows(7)
        .position(|name| name == b"mic.txt")
        .unwrap();
    assert!(offset >= 4096);
    std::thread::sleep(Duration::from_millis(50));
    let mut editor = fs::File::options().write(true).open(&path).unwrap();
    editor.seek(SeekFrom::Start(offset as u64)).unwrap();
    bytes[offset] ^= 1;
    editor.write_all(&bytes[offset..=offset]).unwrap();
    editor.set_modified(modified).unwrap();
    drop(editor);

    let report = file.save(&project.snapshot(), || false);

    assert_eq!(
        report.outcome,
        SaveOutcome::Failed(FileError::ExternalChange)
    );
    assert_eq!(fs::read(path).unwrap(), bytes);
}

#[test]
fn finite_fft_limits_round_trip_across_the_32_bit_boundary() {
    for limit in [u64::from(u32::MAX), u64::from(u32::MAX) + 1] {
        let file = fixture();
        support::edit_manifest(&file, |manifest| {
            manifest["measurements"][1]["source"]["Sweep"]["settings"]["max_fft_points"] =
                json!(limit);
        });
        let (mut project, _) = ProjectFile::open(&file).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let copy = dir.path().join("copy");
        let mut destination = ProjectFile::new(&copy).unwrap();

        project.reanalyze(LINE).unwrap();
        let report = destination.save(&project.snapshot(), || false);

        assert_eq!(report.outcome, SaveOutcome::Saved);
        let (reopened, _) = ProjectFile::open(&copy).unwrap();
        let sweep = reopened.sweep(LINE).unwrap();
        assert_eq!(sweep.settings.max_fft_points, limit);
        assert!(sweep.result().is_some());
    }
}

#[test]
fn unknown_analysis_is_viewable_and_failed_reanalysis_keeps_the_result() {
    for version in [1, 999] {
        let file = fixture();
        support::edit_manifest(&file, |manifest| {
            let sweep = &mut manifest["measurements"][1]["source"]["Sweep"];
            sweep["version"] = json!(version);
            sweep["settings"]["max_fft_points"] = json!(1);
        });
        let (mut project, _) = ProjectFile::open(&file).unwrap();
        let before = project.sweep(LINE).unwrap().result().unwrap().clone();
        let snapshot = project.id();

        let error = project.reanalyze(LINE).unwrap_err();

        if version == 1 {
            assert_eq!(
                error,
                ProjectError::Analysis(AnalysisError::FftLimit { required: 1024 })
            );
        } else {
            assert_eq!(error, ProjectError::UnsupportedAnalysis(version));
        }
        assert_eq!(project.id(), snapshot);
        assert!(Arc::ptr_eq(
            &before,
            project.sweep(LINE).unwrap().result().unwrap()
        ));
    }
}

#[test]
fn missing_manifest_table_reports_a_database_error() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project");
    Database::create(&path).unwrap().close().unwrap();

    let error = ProjectFile::open(&path).err().unwrap();

    assert!(matches!(error, FileError::Database(_)), "{error:?}");
}

#[test]
fn rejects_future_versions_before_decoding_their_contents() {
    let path = fixture();
    support::edit_manifest(&path, |v| {
        *v = json!({"format": "audio-toolkit", "version": 42})
    });
    let db = Database::open(&path).unwrap();
    let tx = db.begin_write().unwrap();
    tx.open_table(support::MANIFEST)
        .unwrap()
        .insert("extra", b"future data".as_slice())
        .unwrap();
    tx.commit().unwrap();
    db.close().unwrap();
    let before = fs::read(&path).unwrap();

    let error = ProjectFile::open(&path).err().unwrap();

    assert_eq!(
        error,
        FileError::UnsupportedVersion {
            version: 42,
            min: 1,
            max: 1
        }
    );
    assert_eq!(before, fs::read(path).unwrap());
}

#[test]
fn incremental_details_edit_keeps_the_capture_time_and_advances_one_revision() {
    let path = fixture();
    let (mut project, mut file) = ProjectFile::open(&path).unwrap();
    let recording = project.sweep(LINE).unwrap().recording;
    let captured = project.captured_at(recording).unwrap();
    assert_eq!(
        captured,
        std::time::UNIX_EPOCH + Duration::new(1_700_000_000, 123_456_700)
    );
    let before = project.id();
    let details = MeasurementDetails {
        speaker: "Left".into(),
        notes: "Grille off\r\nOn stand\n".into(),
        position: MeasurementPosition {
            name: "Seat A".into(),
            horizontal_degrees: Some(0.0),
            vertical_degrees: None,
            distance_m: Some(1.25),
        },
    };

    project.set_details(LINE, details.clone()).unwrap();
    assert_eq!(project.id().revision, before.revision + 1);
    project.set_details(LINE, details.clone()).unwrap();
    let report = file.save(&project.snapshot(), || false);

    assert_eq!(report.outcome, SaveOutcome::Saved);
    let (opened, _) = ProjectFile::open(path).unwrap();
    assert_eq!(opened.id().revision, before.revision + 1);
    assert_eq!(opened.captured_at(recording).unwrap(), captured);
    assert_eq!(opened.measurement(LINE).unwrap().details, details);
}

#[test]
fn both_save_paths_keep_capture_precision_beyond_the_host_clock() {
    let path = fixture();
    let timestamp = json!({"secs_since_epoch": 1_700_000_000, "nanos_since_epoch": 123_456_789});
    support::edit_manifest(&path, |v| {
        v["recordings"][0]["captured_at"] = timestamp.clone();
        v["recordings"][1]["captured_at"] =
            json!({"secs_since_epoch": 1, "nanos_since_epoch": 500_000_000, "before_epoch": true});
    });
    let (mut project, mut file) = ProjectFile::open(&path).unwrap();
    assert_eq!(
        project.captured_at(RecordingId(1)).unwrap(),
        std::time::UNIX_EPOCH - Duration::from_millis(1500)
    );
    let dir = tempfile::tempdir().unwrap();
    let copy = dir.path().join("copy");
    let mut destination = ProjectFile::new(&copy).unwrap();

    project.rename(LINE, Some("Edited".into())).unwrap();
    let snapshot = project.snapshot();
    for target in [&mut file, &mut destination] {
        assert_eq!(target.save(&snapshot, || false).outcome, SaveOutcome::Saved);
    }

    for saved in [&*path, copy.as_path()] {
        let db = Database::builder().open_read_only(saved).unwrap();
        let tx = db.begin_read().unwrap();
        let json = support::manifest(&tx);
        assert_eq!(json["recordings"][0]["captured_at"], timestamp);
        assert_eq!(json["recordings"][1]["captured_at"]["before_epoch"], true);
    }
}

#[test]
fn rejects_invalid_links_counts_and_encodings() {
    for (pointer, replacement) in [
        ("/format", json!("other")),
        ("/measurements/0/source/Average", json!([2])),
        ("/measurements/0/details/position/distance_m", json!(-1.0)),
        ("/measurements/0/source/Average", json!([1, 1])),
        ("/measurements/2/source/Live/reference", json!(3)),
        ("/measurements/1/source/Sweep/recording", json!(50)),
        ("/measurements/2/id", json!(0)),
        ("/recordings/1/id", json!(0)),
        ("/recordings/0/frames", json!(10)),
        (
            "/recordings/0/captured_at/secs_since_epoch",
            json!(u64::MAX),
        ),
        (
            "/recordings/0/captured_at/nanos_since_epoch",
            json!(1_000_000_000),
        ),
        ("/recordings/0/inputs/0/samples/count", json!(u64::MAX)),
        ("/recordings/0/inputs/0/samples/chunk_bytes", json!(0)),
        (
            "/measurements/1/source/Sweep/analysis/Complete/transfer/chunk_bytes",
            json!(261_888),
        ),
        ("/recordings/0/inputs/0/samples/encoding", json!("unknown")),
        ("/recordings/0/inputs/1/samples/id", json!(1)),
    ] {
        let path = fixture();
        support::edit_manifest(&path, |v| *v.pointer_mut(pointer).unwrap() = replacement);

        assert!(ProjectFile::open(&path).is_err(), "{pointer}");
    }
}

fn edit_chunk(path: &Path, id: u64, change: impl FnOnce(Vec<u8>) -> Option<Vec<u8>>) {
    let db = Database::open(path).unwrap();
    let tx = db.begin_write().unwrap();
    {
        let mut arrays = tx.open_table(ARRAYS).unwrap();
        let key = id << 32;
        let bytes = arrays.remove(key).unwrap().unwrap().value().to_vec();
        if let Some(bytes) = change(bytes) {
            arrays.insert(key, bytes.as_slice()).unwrap();
        }
    }
    tx.commit().unwrap();
    db.close().unwrap();
}

#[test]
fn incremental_save_replaces_both_traces_after_reanalysis() {
    let path = fixture();
    // Distinguish the saved transfer ratio and impulse amplitude from a fresh
    // analysis while keeping the original frequency and time coordinates.
    edit_chunk(&path, 5, |mut bytes| {
        bytes[9..17].copy_from_slice(&42_f64.to_le_bytes());
        Some(bytes)
    });
    edit_chunk(&path, 6, |mut bytes| {
        bytes[8..16].copy_from_slice(&7_f64.to_le_bytes());
        Some(bytes)
    });
    let (mut project, mut file) = ProjectFile::open(&path).unwrap();
    let before = project.id();
    let old = project.sweep(LINE).unwrap().result().unwrap().clone();

    project.reanalyze(LINE).unwrap();
    let report = file.save(&project.snapshot(), || false);

    assert_eq!(report.outcome, SaveOutcome::Saved);
    assert_eq!(report.snapshot.revision, before.revision + 1);
    let fresh = project.sweep(LINE).unwrap().result().unwrap();
    assert_ne!(old.transfer_function()[0], fresh.transfer_function()[0]);
    assert_ne!(old.impulse()[0], fresh.impulse()[0]);
    let (reopened, _) = ProjectFile::open(&path).unwrap();
    assert_eq!(reopened.id(), report.snapshot);
    let saved = reopened.sweep(LINE).unwrap().result().unwrap();
    assert_eq!(saved.transfer_function(), fresh.transfer_function());
    assert_eq!(saved.impulse(), fresh.impulse());
}

#[test]
fn impulse_presence_matches_the_measured_bins() {
    for (weak, empty) in [(true, false), (false, true), (true, true)] {
        let path = fixture();
        if weak {
            edit_chunk(&path, 5, |mut bytes| {
                let (bins, remainder) = bytes.as_chunks_mut::<25>();
                assert!(remainder.is_empty());
                for bin in bins {
                    bin[8] = 1;
                }
                Some(bytes)
            });
        }
        if empty {
            edit_chunk(&path, 6, |_| None);
            support::edit_manifest(&path, |v| {
                v["measurements"][1]["source"]["Sweep"]["analysis"]["Complete"]["impulse"]
                    ["count"] = json!(0);
            });
        }

        let result = ProjectFile::open(&path);

        if weak && empty {
            let (project, _) = result.unwrap();
            assert!(project
                .sweep(LINE)
                .unwrap()
                .result()
                .unwrap()
                .impulse_peak()
                .is_none());
        } else {
            assert!(result.is_err(), "weak={weak}, empty={empty}");
        }
    }
}

#[test]
fn rejects_off_grid_impulse_times_but_preserves_unfamiliar_versions() {
    let path = fixture();
    edit_chunk(&path, 6, |mut bytes| {
        // Keep the 100 Hz recording's impulse ordered but move the second point.
        bytes[16..24].copy_from_slice(&0.009f64.to_le_bytes());
        Some(bytes)
    });

    assert!(ProjectFile::open(&path).is_err());
    support::edit_manifest(&path, |v| {
        v["measurements"][1]["source"]["Sweep"]["version"] = json!(999)
    });
    let (project, _) = ProjectFile::open(&path).unwrap();
    assert_eq!(
        project.sweep(LINE).unwrap().result().unwrap().impulse()[1].seconds,
        0.009
    );
}

#[test]
fn rejects_non_finite_transfer_ratios_and_impulse_amplitudes() {
    for (id, offset, value) in [
        (5, 9, f64::NAN),
        (5, 17, f64::INFINITY),
        (6, 8, f64::NEG_INFINITY),
    ] {
        let path = fixture();
        edit_chunk(&path, id, |mut bytes| {
            bytes[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
            Some(bytes)
        });

        assert!(ProjectFile::open(path).is_err());
    }
}

#[test]
fn rejects_missing_short_and_invalid_transfer_chunks() {
    for status in [None, Some(3), Some(2), Some(255)] {
        let path = fixture();
        edit_chunk(&path, 5, |mut bytes| {
            let status = status?;
            if status == 255 {
                bytes.pop();
            } else {
                bytes[8] = status;
            }
            Some(bytes)
        });

        assert!(ProjectFile::open(path).is_err());
    }
}

#[test]
fn retry_after_failed_staging_uses_the_last_good_revision() {
    let path = fixture();
    let (mut project, mut file) = ProjectFile::open(&path).unwrap();
    let saved = project.id();
    project
        .rename(LINE, Some("x".repeat(17 * 1024 * 1024)))
        .unwrap();

    let report = file.save(&project.snapshot(), || false);

    assert!(matches!(report.outcome, SaveOutcome::Failed(_)));
    assert_eq!(ProjectFile::open(&path).unwrap().0.id(), saved);
    project.rename(LINE, Some("corrected".into())).unwrap();
    assert_eq!(
        file.save(&project.snapshot(), || false).outcome,
        SaveOutcome::Saved
    );
    let reopened = ProjectFile::open(&path).unwrap().0;
    assert_eq!(
        reopened.measurement(LINE).unwrap().name.as_deref(),
        Some("corrected")
    );
    assert_eq!(reopened.id(), project.id());
}
