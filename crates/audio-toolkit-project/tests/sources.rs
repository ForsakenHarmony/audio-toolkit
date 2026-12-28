#[path = "../../audio-toolkit-measurement/tests/common/channels.rs"]
mod channels;
#[path = "../../audio-toolkit-measurement/tests/common/mod.rs"]
mod common;

use audio_toolkit_analysis::{AnalysisError, ChannelRole, SweepAnalysis};
use audio_toolkit_measurement::{InputRecording, SweepCapture, SweepRecording};
use audio_toolkit_project::*;
use std::sync::Arc;

fn capture(rate: u32) -> Arc<SweepRecording> {
    let (mut request, mut backend) = channels::microphone_and_loopback();
    request.stream.rate_hz = rate;
    backend.config.rate_hz = rate;
    backend.connections[1].impulse = vec![40.];
    SweepCapture::new(request).run(&mut backend).unwrap()
}

#[test]
fn retry_keeps_the_recording_and_channel_after_renaming_and_reordering() {
    let mut project = ProjectData::default();
    let audio = capture(44_100);
    let shared = project.add_recording(Recording::Sweep(audio.clone()));
    let other = project.add_recording(Recording::Sweep(capture(48_000)));
    let mut limited = SweepAnalysis::new(0);
    limited.max_fft_points = 1;
    let line = project.add_sweep(shared, limited).unwrap();
    let second = project.add_sweep(other, SweepAnalysis::new(1)).unwrap();
    let mic = project.add_sweep(shared, SweepAnalysis::new(1)).unwrap();

    let run = project.analysis(line).unwrap().run();
    project.finish(run).unwrap();
    assert!(matches!(
        project.sweep(line).unwrap().analysis,
        Analysis::Failed(AnalysisError::FftLimit { .. })
    ));
    assert_eq!(project.sweep(line).unwrap().settings.max_fft_points, 1);
    project
        .finish(project.analysis(mic).unwrap().run())
        .unwrap();
    project.rename(line, Some("Loopback".into())).unwrap();
    project.move_to(mic, 0).unwrap();
    project.retry(line).unwrap();
    project
        .finish(project.analysis(line).unwrap().run())
        .unwrap();

    assert_eq!(project.measurements().next().unwrap().id, mic);
    assert_eq!(
        project.measurement(line).unwrap().name.as_deref(),
        Some("Loopback")
    );
    assert_eq!(project.measurement(mic).unwrap().name, None);
    let sweep = project.sweep(line).unwrap();
    assert_eq!(sweep.recording, shared);
    assert_eq!(sweep.version, 1);
    assert_eq!(sweep.settings.max_fft_points, usize::MAX);
    let result = sweep.result().unwrap();
    assert!(Arc::ptr_eq(result.source(), &audio));
    assert!(result.source().inputs()[1].reached_full_scale);
    assert_eq!(result.channel(ChannelRole::Measurement).index, 0);
    assert_eq!(result.channel(ChannelRole::Reference).index, 2);
    let mic = project.sweep(mic).unwrap().result().unwrap();
    assert!(Arc::ptr_eq(mic.source(), &audio));
    assert_eq!(mic.channel(ChannelRole::Measurement).index, 1);
    assert_eq!(project.sweep(second).unwrap().recording, other);
    assert_eq!(
        project.sweep_audio(second).unwrap().streams().input.rate_hz,
        48_000
    );
    assert!(matches!(
        project.sweep(second).unwrap().analysis,
        Analysis::Pending
    ));
}

fn aligned() -> InputRecording {
    use audio_toolkit_measurement::{Channel, RecordedInput, StreamInfo};
    let channel = |index, samples| RecordedInput {
        channel: Channel {
            index,
            description: format!("Input {index}"),
        },
        samples,
        reached_full_scale: false,
        truncated: false,
    };
    InputRecording::new(
        "CoreAudio".into(),
        "usb".into(),
        StreamInfo {
            device_description: "Interface".into(),
            rate_hz: 48_000,
            channels: 4,
            format: "f32".into(),
            buffer_frames: Some(64),
            first_sample_time: Some(std::time::Duration::from_secs(8)),
        },
        vec![channel(3, vec![0., 0.25]), channel(1, vec![0.5; 2])],
    )
    .unwrap()
}

#[test]
fn live_roles_use_aligned_device_channels_without_playback() {
    let mut project = ProjectData::default();
    let recording = project.add_recording(Recording::Inputs(Arc::new(aligned())));
    let live = project.add_live(recording, 3, 1).unwrap();

    let Source::Live {
        recording: id,
        measurement,
        reference,
    } = project.measurement(live).unwrap().source
    else {
        panic!()
    };
    assert_eq!((id, measurement, reference), (recording, 3, 1));
    let Recording::Inputs(audio) = project.recording(id).unwrap() else {
        panic!()
    };
    assert_eq!(audio.inputs()[0].samples, [0., 0.25]);
    assert_eq!(audio.stream().first_sample_time.unwrap().as_secs(), 8);
    assert!(project.add_live(id, 3, 3).is_err());
    assert!(project.add_live(id, 3, 0).is_err());
    assert!(project.add_sweep(id, SweepAnalysis::new(1)).is_err());
    assert!(project.add_live(RecordingId(100), 3, 1).is_err());
    assert_eq!(project.measurements().len(), 1);
}

fn add_live_pair(project: &mut ProjectData) -> (RecordingId, MeasurementId, MeasurementId) {
    let recording = project.add_recording(Recording::Inputs(Arc::new(aligned())));
    let a = project.add_live(recording, 3, 1).unwrap();
    let b = project.add_live(recording, 1, 3).unwrap();
    (recording, a, b)
}

#[test]
fn averages_keep_direct_sources_and_reject_invalid_links() {
    let mut project = ProjectData::default();
    let (_, a, b) = add_live_pair(&mut project);
    let pair = project.add_average(vec![a, b]).unwrap();
    let outer = project.add_average(vec![pair, a]).unwrap();

    project.move_to(outer, 0).unwrap();
    project.rename(pair, Some("Pair".into())).unwrap();

    let Source::Average(inputs) = &project.measurement(outer).unwrap().source else {
        panic!()
    };
    assert_eq!(inputs, &[pair, a]);
    assert!(project.add_average(vec![a, a]).is_err());
    assert!(project.add_average(vec![]).is_err());
    assert!(project.add_average(vec![a, MeasurementId(4)]).is_err());
    assert_eq!(project.measurements().len(), 4);
}

#[test]
fn only_successful_removal_and_undo_advance_the_saved_revision() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project");
    let mut file = ProjectFile::new(&path).unwrap();
    let mut project = ProjectData::default();
    let (_, a, b) = add_live_pair(&mut project);
    let average = project.add_average(vec![a, b]).unwrap();
    let audio = project.add_recording(Recording::Sweep(capture(44_100)));
    let sweep = project.add_sweep(audio, SweepAnalysis::new(0)).unwrap();
    let before = project.id();

    assert!(project.remove_measurement(a).is_err());
    assert_eq!(project.id(), before);
    let mut undo = Vec::new();
    for id in [average, a, sweep] {
        let revision = project.id().revision;
        undo.push(project.remove_measurement(id).unwrap());
        assert_eq!(project.id().revision, revision + 1);
    }
    for removed in undo.into_iter().rev() {
        let revision = project.id().revision;
        project.restore_measurement(removed).unwrap();
        assert_eq!(project.id().revision, revision + 1);
    }

    let removed = project.remove_measurement(average).unwrap();
    let saved = project.id();
    assert_eq!(
        file.save(&project.snapshot(), || false).outcome,
        SaveOutcome::Saved
    );
    let (mut reopened, _) = ProjectFile::open(&path).unwrap();

    assert_eq!(reopened.id(), saved);
    assert_eq!(
        reopened.restore_measurement(removed),
        Err(ProjectError::WrongProject)
    );
    assert_eq!(reopened.id(), saved);
}

#[test]
fn either_live_measurement_can_restore_the_shared_recording() {
    let mut project = ProjectData::default();
    let audio = Arc::new(aligned());
    let recording = project.add_recording(Recording::Inputs(audio.clone()));
    let first = project.add_live(recording, 3, 1).unwrap();
    let second = project.add_live(recording, 1, 3).unwrap();

    let removed_first = project.remove_measurement(first).unwrap();
    assert!(project.recording(recording).is_ok());
    let removed_second = project.remove_measurement(second).unwrap();
    assert!(!project.can_remove_measurement(first));

    let restore_audio = |project: &mut ProjectData, removed| {
        assert!(project.recording(recording).is_err());
        project.restore_measurement(removed).unwrap();
        let Recording::Inputs(restored) = project.recording(recording).unwrap() else {
            panic!()
        };
        assert!(Arc::ptr_eq(restored, &audio));
    };
    restore_audio(&mut project, removed_first);
    let removed_first = project.remove_measurement(first).unwrap();
    restore_audio(&mut project, removed_second);
    project.restore_measurement(removed_first).unwrap();

    assert_eq!(project.recordings().count(), 1);
    assert_eq!(project.measurements().len(), 2);
}

#[test]
fn removing_an_average_releases_its_direct_sources_until_undo() {
    let mut project = ProjectData::default();
    let (recording, a, b) = add_live_pair(&mut project);
    let pair = project.add_average(vec![a, b]).unwrap();
    let outer = project.add_average(vec![pair, a]).unwrap();
    project.rename(outer, Some("Weighted".into())).unwrap();
    project.move_to(outer, 0).unwrap();

    for id in [a, b, pair] {
        assert!(!project.can_remove_measurement(id));
        assert_eq!(
            project.remove_measurement(id).err(),
            Some(ProjectError::MeasurementInUse(id))
        );
    }
    let removed = project.remove_measurement(outer).unwrap();
    assert!(project.can_remove_measurement(pair));
    assert!(!project.can_remove_measurement(a));
    assert!(project.recording(recording).is_ok());

    project.restore_measurement(removed).unwrap();

    assert!(!project.can_remove_measurement(pair));
    let restored = project.measurements().next().unwrap();
    assert_eq!(restored.id, outer);
    assert_eq!(restored.name.as_deref(), Some("Weighted"));
    assert!(matches!(&restored.source, Source::Average(ids) if ids == &[pair, a]));
}

#[test]
fn restoring_an_average_requires_all_of_its_sources() {
    let mut project = ProjectData::default();
    let (_, a, b) = add_live_pair(&mut project);
    let pair = project.add_average(vec![a, b]).unwrap();
    let removed = project.remove_measurement(pair).unwrap();
    project.remove_measurement(b).unwrap();

    let result = project.restore_measurement(removed);

    assert_eq!(result, Err(ProjectError::MissingMeasurement(b)));
    assert!(project.measurement(pair).is_err());
    assert!(project.can_remove_measurement(a));
}

#[test]
fn deleting_and_restoring_shared_sweeps_preserves_links_without_reusing_ids() {
    let mut project = ProjectData::default();
    let shared = project.add_recording(Recording::Sweep(capture(44_100)));
    let first = project.add_sweep(shared, SweepAnalysis::new(0)).unwrap();
    let second = project.add_sweep(shared, SweepAnalysis::new(1)).unwrap();
    assert!(project.add_average(vec![first, second]).is_err());
    let saved = project.remove_measurement(first).unwrap();
    assert!(project.sweep(first).is_err());
    assert_eq!(project.sweep(second).unwrap().recording, shared);
    let next = project.remove_measurement(second).unwrap();
    assert!(project.recording(shared).is_err());

    let other = project.add_recording(Recording::Sweep(capture(48_000)));
    assert!(project.add_sweep(shared, SweepAnalysis::new(0)).is_err());
    assert!(project.add_sweep(other, SweepAnalysis::new(2)).is_err());
    let third = project.add_sweep(other, SweepAnalysis::new(1)).unwrap();
    project.restore_measurement(next).unwrap();
    project.restore_measurement(saved).unwrap();

    assert_eq!(
        project.measurements().map(|m| m.id).collect::<Vec<_>>(),
        [first, second, third]
    );
    assert!(Arc::ptr_eq(
        project.sweep_audio(first).unwrap(),
        project.sweep_audio(second).unwrap()
    ));
    assert_eq!(project.recordings().count(), 2);
    project
        .finish(project.analysis(first).unwrap().run())
        .unwrap();
    project
        .finish(project.analysis(second).unwrap().run())
        .unwrap();
    project.add_average(vec![second, first]).unwrap();
    assert!(project.remove_measurement(first).is_err());
}

#[test]
fn jobs_and_undo_cannot_cross_projects_even_when_the_audio_is_shared() {
    let audio = capture(44_100);
    let setup = || {
        let mut project = ProjectData::default();
        let recording = project.add_recording(Recording::Sweep(audio.clone()));
        let mut settings = SweepAnalysis::new(1);
        settings.max_fft_points = 1;
        let id = project.add_sweep(recording, settings).unwrap();
        (project, id)
    };
    let (mut first, id) = setup();
    let (mut other, target) = setup();
    let outcome = first.analysis(id).unwrap().run();
    let removed = first.remove_measurement(id).unwrap();

    assert!(other.finish(outcome).is_err());
    assert_eq!(
        other.restore_measurement(removed),
        Err(ProjectError::WrongProject)
    );
    assert!(matches!(
        other.sweep(target).unwrap().analysis,
        Analysis::Pending
    ));
}

#[test]
fn measurement_details_survive_rename_move_and_restore_without_reanalysis() {
    use std::time::{Duration, SystemTime};
    let mut project = ProjectData::default();
    let mut saved = Vec::new();
    for (i, speaker, angle, note) in [
        (0, "Left", Some(0.), "Grille off"),
        (1, "Right", None, "On stand"),
    ] {
        let captured = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000 + i);
        let recording = project.add_recording_at(Recording::Sweep(capture(48_000)), captured);
        let id = project.add_sweep(recording, SweepAnalysis::new(1)).unwrap();
        project.finish(project.analysis(id).unwrap().run()).unwrap();
        let result = project.sweep(id).unwrap().result().unwrap().clone();
        let details = MeasurementDetails {
            speaker: speaker.into(),
            notes: note.into(),
            position: MeasurementPosition {
                name: format!("Seat {i}"),
                horizontal_degrees: angle,
                vertical_degrees: Some(-7.5),
                distance_m: Some(1.25),
            },
        };

        project.set_details(id, details.clone()).unwrap();
        project.rename(id, Some("Same name".into())).unwrap();
        project.move_to(id, 0).unwrap();
        saved.push((id, captured, details, result));
    }
    let removed: Vec<_> = saved
        .iter()
        .map(|(id, ..)| project.remove_measurement(*id).unwrap())
        .collect();
    for sweep in removed.into_iter().rev() {
        project.restore_measurement(sweep).unwrap();
    }

    for (id, captured, details, result) in saved {
        let sweep = project.sweep(id).unwrap();
        assert_eq!(project.captured_at(sweep.recording).unwrap(), captured);
        assert_eq!(project.measurement(id).unwrap().details, details);
        assert!(Arc::ptr_eq(sweep.result().unwrap(), &result));
        assert!(Arc::ptr_eq(
            project.sweep_audio(id).unwrap(),
            result.source()
        ));
    }
}

#[test]
fn measurement_details_reject_invalid_coordinates_without_replacing_saved_values() {
    let mut project = ProjectData::default();
    let recording = project.add_recording(Recording::Sweep(capture(48_000)));
    let id = project.add_sweep(recording, SweepAnalysis::new(1)).unwrap();
    let mut details = MeasurementDetails::default();
    details.position.distance_m = Some(0.);
    project.set_details(id, details.clone()).unwrap();

    for (angle, distance) in [(0., -1.), (f64::NAN, 1.), (0., f64::INFINITY)] {
        let mut invalid = details.clone();
        invalid.position.horizontal_degrees = Some(angle);
        invalid.position.distance_m = Some(distance);

        assert!(project.set_details(id, invalid).is_err());
        assert_eq!(project.measurement(id).unwrap().details, details);
    }
}

#[test]
fn project_routing_can_change_without_retuning_an_earlier_recording() {
    let mut project = ProjectData::default();
    let audio = capture(44_100);
    let original = audio.config().clone();
    project
        .set_routing(Some(AudioRouting {
            host: original.host.clone(),
            rate_hz: original.rate_hz,
            input: Some(RoutedChannel {
                device_id: original.input_device.clone(),
                device_name: "Mic".into(),
                channel: audio.inputs()[0].channel.index,
            }),
            output: Some(RoutedChannel {
                device_id: original.output_device.clone(),
                device_name: "Speakers".into(),
                channel: audio.playback().output.index,
            }),
        }))
        .unwrap();
    let recording = project.add_recording(Recording::Sweep(audio));
    let route = AudioRouting {
        host: "CoreAudio".into(),
        rate_hz: 96_000,
        input: Some(RoutedChannel {
            device_id: "usb-42".into(),
            device_name: "Studio".into(),
            channel: 1,
        }),
        output: Some(RoutedChannel {
            device_id: "usb-42".into(),
            device_name: "Studio".into(),
            channel: 2,
        }),
    };

    project.set_routing(Some(route.clone())).unwrap();

    assert_eq!(project.routing(), Some(&route));
    assert_eq!(project.sample_rate(), 96_000);
    let routed = project.id();
    assert_eq!(
        project.set_routing(Some(AudioRouting {
            rate_hz: 0,
            ..route.clone()
        })),
        Err(ProjectError::InvalidRate)
    );
    assert_eq!(project.id(), routed);
    assert_eq!(project.routing(), Some(&route));

    project.set_routing(None).unwrap();

    assert_ne!(project.id(), routed);
    assert!(project.routing().is_none());
    assert_eq!(project.sample_rate(), 96_000);
    let Recording::Sweep(audio) = project.recording(recording).unwrap() else {
        panic!()
    };
    assert_eq!(audio.config().rate_hz, 44_100);
    assert_eq!(audio.config(), &original);
}
