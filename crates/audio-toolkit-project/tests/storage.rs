mod support;

use audio_toolkit_project::*;

#[test]
fn offline_routing_belongs_to_the_saved_revision() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project");
    let mut file = ProjectFile::new(&path).unwrap();
    let mut project = ProjectData::default();
    let route = AudioRouting {
        host: "Unavailable host".into(),
        rate_hz: 32_000,
        input: Some(RoutedChannel {
            device_id: "offline-42".into(),
            device_name: "Disconnected interface".into(),
            channel: 3,
        }),
        output: None,
    };
    let empty = project.id();
    project.set_routing(Some(route.clone())).unwrap();
    assert_ne!(project.id(), empty);
    let first = project.snapshot();
    project.set_routing(Some(route.clone())).unwrap();
    assert_eq!(project.id(), first.id());
    project.set_sample_rate(96_000).unwrap();

    assert_eq!(file.save(&first, || false).outcome, SaveOutcome::Saved);
    let (opened, _) = ProjectFile::open(&path).unwrap();

    assert_eq!(opened.id(), first.id());
    assert_eq!(opened.routing(), Some(&route));
    assert_eq!(opened.sample_rate(), 32_000);
    assert_ne!(opened.id(), project.id());

    let next = project.snapshot();
    assert_eq!(file.save(&next, || false).outcome, SaveOutcome::Saved);
    let (edited, _) = ProjectFile::open(&path).unwrap();
    assert_eq!(edited.sample_rate(), 96_000);
    assert_eq!(
        edited.routing(),
        Some(&AudioRouting {
            rate_hz: 96_000,
            ..route
        })
    );
}

#[test]
fn late_completion_only_covers_the_snapshot_that_was_saved() {
    let mut project = ProjectData::default();
    let first = project.snapshot();
    project.set_sample_rate(96_000).unwrap();
    let edited = project.snapshot();

    let saved = first.report(SaveOutcome::Saved);

    assert_eq!(saved.snapshot, first.id());
    assert_ne!(saved.snapshot, edited.id());
    assert_eq!(saved.snapshot.project, edited.id().project);
    assert_ne!(
        saved.snapshot.project,
        ProjectData::default().snapshot().id().project
    );
    for outcome in [
        SaveOutcome::Cancelled,
        SaveOutcome::Failed(FileError::Other("disk full".into())),
        SaveOutcome::Discarded,
    ] {
        let report = edited.report(outcome.clone());
        assert_eq!(report.snapshot, edited.id());
        assert_eq!(report.outcome, outcome);
    }
}

#[path = "../../audio-toolkit-measurement/tests/common/channels.rs"]
mod channels;
#[path = "../../audio-toolkit-measurement/tests/common/mod.rs"]
mod common;

use audio_toolkit_analysis::{
    AnalysisError, ImpulsePoint, SweepAnalysis, TransferEstimate, TransferPoint,
};
use audio_toolkit_measurement::SweepCapture;
use std::sync::Arc;

fn capture(project: &mut ProjectData, rate: u32) -> RecordingId {
    let (mut request, mut backend) = channels::microphone_and_loopback();
    request.stream.rate_hz = rate;
    request.sweep.peak_dbfs = -19.12345;
    backend.config.rate_hz = rate;
    backend.connections[0].impulse = vec![40.];
    let recording = SweepCapture::new(request).run(&mut backend).unwrap();
    project.add_recording(Recording::Sweep(recording))
}

fn transfer_bits(point: &TransferPoint) -> (u64, u8, u64, u64) {
    let hz = point.hz.to_bits();
    match point.estimate {
        TransferEstimate::Measured(r) => (hz, 0, r.re.to_bits(), r.im.to_bits()),
        TransferEstimate::WeakExcitation(r) => (hz, 1, r.re.to_bits(), r.im.to_bits()),
        TransferEstimate::NoExcitation => (hz, 2, 0, 0),
    }
}

fn impulse_bits(point: &ImpulsePoint) -> (u64, u64) {
    (point.seconds.to_bits(), point.relative_amplitude.to_bits())
}

#[test]
fn version_one_chunks_hold_whole_elements_of_each_encoding() {
    use redb::{Database, ReadableDatabase, ReadableTable, TableDefinition};

    let mut project = ProjectData::default();
    let recording = capture(&mut project, 48_000);
    let id = project.add_sweep(recording, SweepAnalysis::new(0)).unwrap();
    project.finish(project.analysis(id).unwrap().run()).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project");
    let mut file = ProjectFile::new(&path).unwrap();

    assert_eq!(
        file.save(&project.snapshot(), || false).outcome,
        SaveOutcome::Saved
    );

    let db = Database::builder().open_read_only(&path).unwrap();
    let tx = db.begin_read().unwrap();
    let manifest = tx.open_table(support::MANIFEST).unwrap();
    let json: serde_json::Value =
        serde_json::from_slice(manifest.get("manifest").unwrap().unwrap().value()).unwrap();
    let arrays = tx
        .open_table(TableDefinition::<u64, &[u8]>::new("arrays"))
        .unwrap();
    let result = &json["measurements"][0]["source"]["Sweep"]["analysis"]["Complete"];
    for (array, width, full_bytes) in [
        (&json["recordings"][0]["inputs"][0]["samples"], 4, 261_888),
        (&result["impulse"], 16, 261_888),
        (&result["transfer"], 25, 261_875),
    ] {
        assert_eq!(array["chunk_bytes"], full_bytes);
        let first = array["id"].as_u64().unwrap() << 32;
        let count = usize::try_from(array["count"].as_u64().unwrap()).unwrap();
        let bytes = count * width;
        assert!(bytes > full_bytes);
        for (index, offset) in (0..bytes).step_by(full_bytes).enumerate() {
            let chunk = arrays.get(first + index as u64).unwrap().unwrap();
            let len = chunk.value().len();
            assert_eq!(len, (bytes - offset).min(full_bytes));
            assert_eq!(len % width, 0);
        }
    }
}

#[test]
fn offline_copy_keeps_mixed_rates_shared_samples_and_all_analysis_states() {
    let mut project = ProjectData::default();
    project.set_sample_rate(96_000).unwrap();
    let shared = capture(&mut project, 44_100);
    let second = capture(&mut project, 48_000);
    let line = project.add_sweep(shared, SweepAnalysis::new(0)).unwrap();
    let mic = project
        .add_sweep(
            shared,
            SweepAnalysis {
                response_input_index: 1,
                max_fft_points: 1,
            },
        )
        .unwrap();
    let pending = project.add_sweep(second, SweepAnalysis::new(1)).unwrap();
    for id in [line, mic] {
        project.finish(project.analysis(id).unwrap().run()).unwrap();
    }
    let job = project.analysis(pending).unwrap();
    project
        .rename(line, Some("Electrical loopback".into()))
        .unwrap();
    project.move_to(pending, 0).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("original");
    let copy = dir.path().join("offline");
    let mut file = ProjectFile::new(&path).unwrap();

    let report = file.save(&project.snapshot(), || false);
    assert_eq!(report.outcome, SaveOutcome::Saved);
    std::fs::copy(path, &copy).unwrap();
    let (mut opened, _) = ProjectFile::open(&copy).unwrap();

    assert_eq!(opened.id(), project.id());
    assert_eq!(opened.sample_rate(), 96_000);
    assert_eq!(opened.recordings().count(), 2);
    assert_eq!(opened.measurements().next().unwrap().id, pending);
    assert_eq!(
        opened.measurement(line).unwrap().name.as_deref(),
        Some("Electrical loopback")
    );
    assert!(matches!(
        opened.sweep(pending).unwrap().analysis,
        Analysis::Pending
    ));
    assert_eq!(opened.finish(job.run()), Err(ProjectError::WrongAnalysis));
    assert!(matches!(
        opened.sweep(mic).unwrap().analysis,
        Analysis::Failed(AnalysisError::FftLimit { required: 524288 })
    ));
    assert_eq!(opened.sweep(mic).unwrap().settings.max_fft_points, 1);
    let audio = opened.sweep_audio(mic).unwrap();
    assert!(audio.input(1).unwrap().reached_full_scale);
    assert!(!audio.input(0).unwrap().reached_full_scale);
    let after = opened.sweep(line).unwrap().result().unwrap();
    let before = project.sweep(line).unwrap().result().unwrap();
    assert!(Arc::ptr_eq(
        after.source(),
        opened.sweep_audio(mic).unwrap()
    ));
    assert!(before
        .transfer_function()
        .iter()
        .map(transfer_bits)
        .eq(after.transfer_function().iter().map(transfer_bits)));
    assert!(before
        .impulse()
        .iter()
        .map(impulse_bits)
        .eq(after.impulse().iter().map(impulse_bits)));
    assert_eq!(
        before.impulse_peak().map(impulse_bits),
        after.impulse_peak().map(impulse_bits)
    );
    for id in [line, pending] {
        let a = project.sweep_audio(id).unwrap();
        let b = opened.sweep_audio(id).unwrap();
        assert_eq!(a.config(), b.config());
        assert_eq!(a.streams(), b.streams());
        assert_eq!(a.playback().output, b.playback().output);
        assert_eq!(a.playback().sweep.settings(), b.playback().sweep.settings());
        let bits = |samples: &[f32]| samples.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
        assert_eq!(bits(&a.playback().samples), bits(&b.playback().samples));
        assert_eq!(a.inputs().len(), b.inputs().len());
        for (old, new) in a.inputs().iter().zip(b.inputs()) {
            assert_eq!(old.channel, new.channel);
            assert_eq!(old.reached_full_scale, new.reached_full_scale);
            assert_eq!(old.truncated, new.truncated);
            assert_eq!(bits(&old.samples), bits(&new.samples));
        }
    }
}

#[test]
fn round_trip_delay_exceeding_32_bits_survives_offline_analysis_and_save_as() {
    let dir = tempfile::tempdir().unwrap();
    let original = dir.path().join("original");
    let copy = dir.path().join("copy");
    let mut project = ProjectData::default();
    let recording = capture(&mut project, 1_000);
    let id = project.add_sweep(recording, SweepAnalysis::new(0)).unwrap();
    let mut file = ProjectFile::new(&original).unwrap();
    assert_eq!(
        file.save(&project.snapshot(), || false).outcome,
        SaveOutcome::Saved
    );
    drop(file);
    let delay = u64::from(u32::MAX) + 1;
    support::edit_manifest(&original, |manifest| {
        manifest["recordings"][0]["acquisition"]["Sweep"]["streams"]["minimum_round_trip_frames"] =
            serde_json::json!(delay);
    });

    let (mut project, _) = ProjectFile::open(&original).unwrap();
    project.finish(project.analysis(id).unwrap().run()).unwrap();
    let mut destination = ProjectFile::new(&copy).unwrap();
    let report = destination.save(&project.snapshot(), || false);

    assert_eq!(report.outcome, SaveOutcome::Saved);
    let (reopened, _) = ProjectFile::open(&copy).unwrap();
    let streams = reopened.sweep_audio(id).unwrap().streams();
    assert_eq!(streams.minimum_round_trip_frames, Some(delay));
    assert!(matches!(
        reopened.sweep(id).unwrap().analysis,
        Analysis::Failed(AnalysisError::Truncated)
    ));
}

#[test]
fn rejects_a_result_redirected_to_a_different_recording_rate() {
    let mut project = ProjectData::default();
    let original = capture(&mut project, 44_100);
    let other = capture(&mut project, 48_000);
    let id = project.add_sweep(original, SweepAnalysis::new(0)).unwrap();
    project.finish(project.analysis(id).unwrap().run()).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project");
    let mut file = ProjectFile::new(&path).unwrap();
    assert_eq!(
        file.save(&project.snapshot(), || false).outcome,
        SaveOutcome::Saved
    );

    support::edit_manifest(&path, |v| {
        v["measurements"][0]["source"]["Sweep"]["recording"] = serde_json::json!(other);
    });

    assert!(ProjectFile::open(&path).is_err());
}

#[test]
fn explicit_reanalysis_uses_the_saved_input_gain_and_delay() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sweep");
    let mut project = ProjectData::default();
    let recording = capture(&mut project, 48_000);
    let id = project
        .add_sweep(
            recording,
            SweepAnalysis {
                response_input_index: 0,
                max_fft_points: 524288,
            },
        )
        .unwrap();
    project.finish(project.analysis(id).unwrap().run()).unwrap();
    let mut file = ProjectFile::new(&path).unwrap();
    assert_eq!(
        file.save(&project.snapshot(), || false).outcome,
        SaveOutcome::Saved
    );
    let (mut project, mut file) = ProjectFile::open(&path).unwrap();
    let previous = project.sweep(id).unwrap().result().unwrap().clone();

    project.reanalyze(id).unwrap();

    let result = project.sweep(id).unwrap().result().unwrap();
    assert!(!Arc::ptr_eq(&previous, result));
    assert!(Arc::ptr_eq(previous.source(), result.source()));
    let peak = result.impulse_peak().unwrap();
    assert!((peak.seconds * 48_000. - 3.).abs() <= 1.);
    assert!((20. * (peak.relative_amplitude / 0.5).log10()).abs() < 0.1);
    for hz in [100., 1000., 10_000.] {
        let bin = result
            .transfer_function()
            .iter()
            .min_by(|a, b| (a.hz - hz).abs().total_cmp(&(b.hz - hz).abs()))
            .unwrap();
        assert!((bin.magnitude_db().unwrap() - 20. * 0.5_f64.log10()).abs() < 0.1);
        let phase_error =
            bin.phase_radians().unwrap() + std::f64::consts::TAU * bin.hz * 3. / 48_000.;
        assert!(phase_error.sin().atan2(phase_error.cos()).abs() < 0.001);
    }
    assert_eq!(
        file.save(&project.snapshot(), || false).outcome,
        SaveOutcome::Saved
    );
    let (reopened, _) = ProjectFile::open(&path).unwrap();
    assert_eq!(reopened.id(), project.id());
    assert_eq!(
        reopened.sweep(id).unwrap().result().unwrap().impulse(),
        result.impulse()
    );
}

#[test]
fn original_microphone_calibration_travels_with_the_sweep() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("mic");
    let mut project = ProjectData::default();
    let recording = capture(&mut project, 44_100);
    let calibration = Calibration {
        name: "Mic 452".into(),
        contents: "100 -0.0032\n10000 0.17258\n".into(),
    };
    let id = project
        .add_sweep_with_calibration(recording, SweepAnalysis::new(1), Some(calibration.clone()))
        .unwrap();

    let mut file = ProjectFile::new(&path).unwrap();
    assert_eq!(
        file.save(&project.snapshot(), || false).outcome,
        SaveOutcome::Saved
    );
    let (opened, _) = ProjectFile::open(&path).unwrap();

    assert_eq!(
        opened.sweep(id).unwrap().original_calibration,
        Some(calibration)
    );
}

#[test]
fn incremental_saves_release_only_unreferenced_arrays_and_keep_id_counters() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("edits");
    let mut file = ProjectFile::new(&path).unwrap();
    let mut project = ProjectData::default();
    let shared = capture(&mut project, 100);
    let first = project.add_sweep(shared, SweepAnalysis::new(0)).unwrap();
    let second = project.add_sweep(shared, SweepAnalysis::new(1)).unwrap();
    project
        .finish(project.analysis(first).unwrap().run())
        .unwrap();
    assert_eq!(
        file.save(&project.snapshot(), || false).outcome,
        SaveOutcome::Saved
    );
    let old = project.snapshot();
    project.rename(second, Some("Mic".into())).unwrap();
    project.remove_measurement(first).unwrap();

    assert_eq!(file.save(&old, || false).outcome, SaveOutcome::Saved);
    assert!(ProjectFile::open(&path)
        .unwrap()
        .0
        .sweep(first)
        .unwrap()
        .result()
        .is_some());
    assert_eq!(
        file.save(&project.snapshot(), || false).outcome,
        SaveOutcome::Saved
    );
    let (mut current, mut file) = ProjectFile::open(&path).unwrap();
    assert!(current.sweep(first).is_err());
    assert_eq!(current.sweep(second).unwrap().recording, shared);
    assert_eq!(
        current.measurement(second).unwrap().name.as_deref(),
        Some("Mic")
    );

    current.remove_measurement(second).unwrap();
    assert_eq!(
        file.save(&current.snapshot(), || false).outcome,
        SaveOutcome::Saved
    );
    let (mut empty, mut file) = ProjectFile::open(&path).unwrap();
    assert_eq!(empty.recordings().count(), 0);
    let replacement = capture(&mut empty, 200);
    assert!(replacement > shared);
    assert_eq!(
        file.save(&empty.snapshot(), || false).outcome,
        SaveOutcome::Saved
    );
    let (mut awaiting, _) = ProjectFile::open(&path).unwrap();
    assert_eq!(awaiting.recordings().count(), 1);
    assert!(
        awaiting
            .add_sweep(replacement, SweepAnalysis::new(0))
            .unwrap()
            > second
    );
}
