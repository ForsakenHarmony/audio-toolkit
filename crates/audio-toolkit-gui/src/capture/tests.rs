use super::*;

#[test]
fn sweep_starts_empty_and_routes_the_selected_path_into_both_traces() {
    let mut project = Project::default();

    assert_eq!(project.status(), "Idle");
    assert!(project.measurement().is_none());
    assert_eq!(project.setup.sweep.peak_dbfs, -30.);

    project.setup.input = 1;
    project.setup.output = 1;
    project.setup.rate_hz = 44_100;
    project.setup.sweep.peak_dbfs = -6.;

    let job = project.start(&[]).unwrap();

    assert_eq!(project.status(), "Preparing");
    assert!(project.start(&[]).is_none());

    let analysis = project.captured(job.run(|_| {})).unwrap();

    assert_eq!(project.status(), "Analyzing");
    assert!(!project.can_stop());

    project.analyzed(analysis.run());

    assert_eq!(project.status(), "Complete");
    let result = project.measurement().unwrap();
    assert_eq!(result.source().config().rate_hz, 44_100);
    assert_eq!(result.source().inputs()[0].channel.index, 1);
    assert_eq!(result.source().playback().output.index, 1);
    assert_eq!(result.source().playback().sweep.settings().peak_dbfs, -6.);
    assert!((result.impulse_peak().unwrap().seconds - 0.01).abs() < 0.00003);
    assert!(result
        .transfer_function()
        .iter()
        .any(|point| point.magnitude_db().is_some_and(f64::is_finite)));
}

#[test]
fn stopping_during_recording_discards_partial_input() {
    let mut project = Project::default();
    let job = project.start(&[]).unwrap();

    let result = job.run(|_| {
        assert!(project.status().starts_with("Playing and recording"));
        assert!(project.can_stop());
        project.stop();
    });
    assert!(project.captured(result).is_none());

    assert_eq!(project.status(), "Cancelled");
    assert!(!project.can_stop());
    assert!(project.sweeps().is_empty());
    assert!(project.measurement().is_none());
    assert!(project.start(&[]).is_some());
}

#[test]
fn short_tail_explains_how_to_recover_with_a_new_sweep() {
    let mut project = Project::default();
    project.setup.sweep.tail = std::time::Duration::from_millis(5);

    let result = project.start(&[]).unwrap().run(|_| {});
    let analysis = project.captured(result).unwrap();
    let recording = project.selected().unwrap().recording.clone();
    project.analyzed(analysis.run());

    assert!(project.status().starts_with("Failed"));
    assert!(project.status().contains("longer tail"));
    assert!(project.status().contains("Capture sweep"));
    assert!(project.retry().is_none());
    assert!(project.measurement().is_none());

    project.setup.sweep.tail = std::time::Duration::from_millis(500);
    let result = project.start(&[]).unwrap().run(|_| {});
    let analysis = project.captured(result).unwrap();
    let retry = project.selected().unwrap().recording.clone();
    project.analyzed(analysis.run());

    assert_eq!(project.status(), "Complete");
    assert_eq!(project.sweeps().len(), 2);
    assert!(Arc::ptr_eq(project.sweep(0).recording, &recording));
    assert!(Arc::ptr_eq(project.sweep(1).recording, &retry));
    assert!(project.sweep(0).recording.inputs()[0].truncated);
    assert!(!project.sweep(1).recording.inputs()[0].truncated);
}

#[test]
fn analysis_can_establish_a_short_tail_without_a_backend_flag() {
    let mut project = Project::default();
    let result = project.start(&[]).unwrap().run(|_| {});
    let audio = with_fault(result.ok().unwrap(), AnalysisError::Truncated);
    let job = project.captured(Ok(audio)).unwrap();
    assert!(!project.selected().unwrap().input().truncated);

    project.analyzed(job.run());

    assert!(project.status().contains("longer tail"));
    assert!(project.retry().is_none());
}

#[test]
fn selecting_a_sweep_restores_the_original_result_after_a_rate_change() {
    let mut project = Project::default();
    let first = project.start(&[]).unwrap().run(|_| {});

    let original = first.as_ref().ok().unwrap().clone();
    let analysis = project.captured(first).unwrap();

    assert_eq!(project.sweeps().len(), 1);
    assert!(Arc::ptr_eq(
        project.selected().unwrap().recording,
        &original
    ));

    project.analyzed(analysis.run());
    let measurement = project.measurement().unwrap().clone();

    project.setup.rate_hz = 44_100;
    let second = project.start(&[]).unwrap().run(|_| {});

    let analysis = project.captured(second).unwrap();

    assert!(project.measurement().is_none());

    project.analyzed(analysis.run());

    assert_eq!(project.sweeps().len(), 2);
    assert_eq!(
        project.measurement().unwrap().source().config().rate_hz,
        44_100
    );

    project.select(0);

    assert!(Arc::ptr_eq(project.measurement().unwrap(), &measurement));
    assert_eq!(
        project.selected().unwrap().recording.config().rate_hz,
        48_000
    );
    assert_eq!(project.setup.rate_hz, 44_100);
}

#[test]
fn retry_uses_original_samples_and_warnings_even_if_selection_changes() {
    let mut project = Project::default();
    let original = project.capture_with_analysis_failure();
    let original_color = project.selected().unwrap().color;
    let samples = original.inputs()[0].samples.clone();

    assert!(project.selected().unwrap().error().is_some());
    assert!(original.inputs()[0].reached_full_scale);

    let second = project.start(&[]).unwrap().run(|_| {});
    let analysis = project.captured(second).unwrap();
    let quiet = project.selected().unwrap().recording.clone();
    project.analyzed(analysis.run());

    assert_ne!(project.selected().unwrap().color, original_color);
    assert!(project.retry().is_none());

    project.select(0);

    assert!(project.selected().unwrap().error().is_some());
    project.solo();
    assert_eq!(project.visible().count(), 1);
    assert!(Arc::ptr_eq(
        project.visible().next().unwrap().2.source(),
        &quiet
    ));

    let analysis = project.retry().unwrap();
    project.show_all();
    assert_eq!(project.visible().count(), 1);

    assert!(Arc::ptr_eq(
        &original,
        project.selected().unwrap().recording
    ));
    assert!(project.start(&[]).is_none());
    assert!(project.retry().is_none());

    project.select(1);
    project.analyzed(analysis.run());

    assert_eq!(project.visible().count(), 2);
    assert_eq!(project.sweeps().len(), 2);
    assert!(Arc::ptr_eq(&quiet, project.measurement().unwrap().source()));
    assert!(!quiet.inputs()[0].reached_full_scale);

    project.select(0);

    let restored = project.measurement().unwrap().source();
    assert_eq!(project.selected().unwrap().color, original_color);
    assert!(Arc::ptr_eq(&original, restored));
    assert_eq!(restored.inputs()[0].samples, samples);
    assert!(restored.inputs()[0].reached_full_scale);
}

fn with_fault(audio: Arc<SweepRecording>, fault: AnalysisError) -> Arc<SweepRecording> {
    use audio_toolkit_measurement::SweepPlayback;
    let mut streams = audio.streams().clone();
    let mut playback = SweepPlayback {
        output: audio.playback().output.clone(),
        sweep: audio.playback().sweep,
        samples: audio.playback().samples.clone(),
    };
    let input = &audio.inputs()[0];
    let mut response = RecordedInput {
        channel: input.channel.clone(),
        samples: input.samples.clone(),
        truncated: false,
        reached_full_scale: false,
    };
    match fault {
        AnalysisError::Truncated => {
            streams.minimum_round_trip_frames = Some(playback.sweep.tail_frames() as u64 + 1)
        }
        AnalysisError::NonFinite => response.samples[0] = f32::NAN,
        AnalysisError::NonFinitePlayback => playback.samples[0] = f32::NAN,
        _ => unreachable!(),
    }
    Arc::new(
        SweepRecording::from_samples(audio.config().clone(), streams, playback, vec![response])
            .unwrap(),
    )
}

#[test]
fn unchanged_analysis_cannot_repair_invalid_samples() {
    for error in [AnalysisError::NonFinite, AnalysisError::NonFinitePlayback] {
        let mut project = Project::default();
        let result = project.start(&[]).unwrap().run(|_| {});
        let recording = with_fault(result.ok().unwrap(), error);
        let job = project.captured(Ok(recording.clone())).unwrap();

        project.analyzed(job.run());

        assert!(project.retry().is_none());
        let item = project.selected().unwrap();
        assert!(item.error().is_some());
        assert!(Arc::ptr_eq(&recording, item.recording));
    }
}

#[test]
fn visibility_does_not_change_the_inspected_recording() {
    let mut project = Project::default();
    for _ in 0..2 {
        let result = project.start(&[]).unwrap().run(|_| {});
        let analysis = project.captured(result).unwrap();
        project.analyzed(analysis.run());
    }
    let visible = |p: &Project| p.visible().map(|(i, _, _)| i).collect::<Vec<_>>();

    project.select(0);
    assert_eq!(visible(&project), [0, 1]);
    let first = project.measurement().unwrap().clone();

    project.toggle_visibility(0);
    assert_eq!(visible(&project), [1]);
    project.toggle_visibility(1);
    assert!(visible(&project).is_empty());
    assert!(Arc::ptr_eq(project.measurement().unwrap(), &first));

    project.select(0);
    assert_eq!(visible(&project), [0]);
    project.show_all();
    project.select(1);
    project.solo();
    assert_eq!(visible(&project), [1]);
}

#[test]
fn moving_and_renaming_sweeps_preserves_both_rates_and_retry_sources() {
    let mut p = Project::default();
    let result = p.start(&[]).unwrap().run(|_| {});
    let analysis = p.captured(result).unwrap();
    let original = p.selected().unwrap().recording.clone();
    p.analyzed(analysis.run());
    let measurement = p.measurement().unwrap().clone();
    p.edit_setup(|s| s.rate_hz = 44_100);
    let failed = p.capture_with_analysis_failure();
    let color = p.selected().unwrap().color;

    let folder = p.create_folder("Left", &[0, 1]).unwrap();
    p.rename(Row::Sweep(0), "On axis");
    p.rename(Row::Sweep(1), "On axis");
    p.rename(Row::Folder(folder), "Left speaker");
    p.move_to(&[1], FolderId::DEFAULT);

    assert_eq!(p.label(0), "#1 On axis");
    assert_eq!(p.label(1), "#2 On axis");
    assert_eq!(p.sweep(0).folder, folder);
    assert_eq!(p.selection(), Some(1));
    assert_eq!(p.sweep(1).color, color);
    assert!(p.sweep(1).input().reached_full_scale);
    assert_eq!(failed.config().rate_hz, 44100);
    assert_eq!(original.config().rate_hz, 48000);
    assert!(Arc::ptr_eq(&measurement, p.sweep(0).measurement().unwrap()));
    let analysis = p.retry().unwrap();
    assert!(Arc::ptr_eq(&failed, p.selected().unwrap().recording));
    p.analyzed(analysis.run());
    assert!(Arc::ptr_eq(&failed, p.measurement().unwrap().source()));
}

#[test]
fn deleting_and_restoring_a_selection_keeps_later_captures_and_retry_results() {
    let mut p = Project::default();
    let first = p.capture_with_analysis_failure();
    let f = p.create_folder("Left", &[0]).unwrap();
    let second = p.capture_with_analysis_failure();
    p.select_many(1, vec![0, 1]);

    p.delete_selection(None);
    assert!(p.sweeps().is_empty());
    let third = p.capture_with_analysis_failure();
    assert_eq!(p.label(2), "Sweep 3");
    assert_eq!(p.sweep(2).folder, FolderId::DEFAULT);

    p.undo();
    assert_eq!(p.selection(), Some(1));
    assert_ne!(p.sweep(0).color, p.sweep(2).color);
    assert!(Arc::ptr_eq(p.sweep(0).recording, &first));
    let analysis = p.retry().unwrap();
    assert!(Arc::ptr_eq(p.selected().unwrap().recording, &second));
    p.analyzed(analysis.run());
    p.redo();
    assert_eq!(p.sweeps().len(), 1);
    assert!(Arc::ptr_eq(p.selected().unwrap().recording, &third));

    p.undo();
    assert!(Arc::ptr_eq(p.measurement().unwrap().source(), &second));
    p.remove_folder(f);
    assert!(p.sweeps().iter().all(|s| s.folder == FolderId::DEFAULT));
    p.undo();
    assert_eq!(p.sweep(0).folder, f);
    assert_eq!(p.sweep(1).folder, FolderId::DEFAULT);
    assert_eq!(p.sweep(2).folder, FolderId::DEFAULT);
}

#[test]
fn capturing_after_undoing_folder_removal_keeps_new_sweeps_in_measurements() {
    let mut project = Project::default();
    project.capture_with_analysis_failure();
    let left = project.create_folder("Left", &[0]).unwrap();
    project.remove_folder(left);
    project.undo();

    project.capture_with_analysis_failure();

    assert_eq!(project.sweep(0).folder, left);
    assert_eq!(project.selected().unwrap().folder, FolderId::DEFAULT);
}

#[test]
fn setting_details_for_an_unknown_measurement_returns_an_error_without_recording_history() {
    let mut project = Project::default();

    let result = project.set_details(0, MeasurementDetails::default());

    assert_eq!(
        result,
        Err(ProjectError::MissingMeasurement(MeasurementId(0)))
    );
    assert!(project.history().undo.is_none());
}
