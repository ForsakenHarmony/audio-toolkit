use super::*;

#[test]
fn sweep_starts_empty_and_routes_the_selected_path_into_both_traces() {
    let mut project = Project::default();

    assert_eq!(project.status(), "Idle");
    assert!(project.latest.is_none());
    assert_eq!(project.setup.sweep.peak_dbfs, -30.);

    project.setup.input = 1;
    project.setup.output = 1;
    project.setup.rate = 1;
    project.setup.sweep.peak_dbfs = -6.;

    let job = project.start().unwrap();

    assert_eq!(project.status(), "Preparing");
    assert!(project.start().is_none());

    let recording = project.captured(job.run(|_| {})).unwrap();

    assert_eq!(project.status(), "Analyzing");
    assert!(!project.can_stop());

    project.analyzed(analyze(&recording));

    assert_eq!(project.status(), "Complete");
    let result = project.latest.unwrap();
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
    let job = project.start().unwrap();

    let result = job.run(|_| {
        assert!(project.status().starts_with("Playing and recording"));
        assert!(project.can_stop());
        project.stop();
    });
    assert!(project.captured(result).is_none());

    assert_eq!(project.status(), "Cancelled");
    assert!(!project.can_stop());
    assert!(project.recordings.is_empty());
    assert!(project.latest.is_none());
    assert!(project.start().is_some());
}

#[test]
fn short_tail_explains_how_to_recover_with_a_new_sweep() {
    let mut project = Project::default();
    project.setup.sweep.tail = std::time::Duration::from_millis(5);

    let result = project.start().unwrap().run(|_| {});
    let recording = project.captured(result).unwrap();
    project.analyzed(analyze(&recording));

    assert!(project.status().starts_with("Failed"));
    assert!(project.status().contains("longer tail"));
    assert!(project.status().contains("Capture sweep"));
    assert!(project.latest.is_none());

    project.setup.sweep.tail = std::time::Duration::from_millis(500);
    let result = project.start().unwrap().run(|_| {});
    let retry = project.captured(result).unwrap();
    project.analyzed(analyze(&retry));

    assert_eq!(project.status(), "Complete");
    assert_eq!(project.recordings.len(), 2);
    assert!(Arc::ptr_eq(&project.recordings[0], &recording));
    assert!(Arc::ptr_eq(&project.recordings[1], &retry));
    assert!(project.recordings[0].inputs()[0].truncated);
    assert!(!project.recordings[1].inputs()[0].truncated);
}
