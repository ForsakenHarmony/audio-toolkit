mod common;

use audio_toolkit_measurement::{
    DuplexBackend, DuplexConfig, DuplexStream, FakeBackend, FakeConnection, FakeError, InputBlock,
    PrepareError, RequiredChannels,
};

const STEREO: RequiredChannels = RequiredChannels {
    highest_input: 1,
    highest_output: 1,
};

#[test]
fn arbitrary_blocks_share_delay_history_across_exchanges() {
    let devices = DuplexConfig {
        host: "fake".into(),
        input_device: "in".into(),
        output_device: "out".into(),
        rate_hz: 48_000,
    };

    let mut backend = FakeBackend {
        config: devices.clone(),
        input_channels: 2,
        output_channels: 2,
        connections: vec![FakeConnection {
            output: 1,
            input: 0,
            delay_frames: 2,
            impulse: vec![1., -0.5],
        }],
    };

    let mut stream = backend.prepare(&devices, STEREO).unwrap();

    let mut flags = [false; 2];
    let mut samples = [99.; 6];
    let mut input = InputBlock::new(&mut samples[..4], &mut flags);
    assert_eq!(stream.exchange(&[0., 1., 0., 2.], &mut input).unwrap(), 2);
    assert_eq!(input.samples, &[0.; 4]);
    assert_eq!(input.full_scale, &[false, false]);
    assert!(stream.has_pending_input(0));

    let mut next = InputBlock::new(&mut samples, &mut flags);
    stream.exchange(&[0.; 6], &mut next).unwrap();
    assert_eq!(next.samples, &[1., 0., 1.5, 0., -1., 0.]);
    assert_eq!(next.full_scale, &[true, false]);
    assert!(!stream.has_pending_input(0));
}

#[test]
fn full_scale_follows_the_mixed_input_for_each_block() {
    let mut backend = common::loopback();
    backend.connections.push(FakeConnection {
        output: 0,
        input: 1,
        delay_frames: 0,
        impulse: vec![-1.],
    });
    let mut stream = backend.prepare(&common::settings().stream, STEREO).unwrap();
    let mut samples = [0.; 2];
    let mut flags = [false; 2];
    let mut input = InputBlock::new(&mut samples, &mut flags);

    stream.exchange(&[-0.75, 0., 0.75, 0.], &mut input).unwrap();

    assert_eq!(input.samples, &[0., 1.5]);
    assert_eq!(input.full_scale, &[false, true]);

    stream.exchange(&[1., 0., 1., 0.], &mut input).unwrap();

    assert_eq!(input.samples, &[0., 0.]);
    assert_eq!(input.full_scale, &[false, false]);
}

#[test]
fn rejects_partial_or_unequal_frames_without_advancing_the_stream() {
    let mut backend = common::loopback();
    backend.connections[0].delay_frames = 10;
    let mut stream = backend.prepare(&common::settings().stream, STEREO).unwrap();

    for (out, input) in [(3, 2), (4, 1), (8, 2)] {
        let mut samples = vec![0.; input];
        let mut flags = [false; 2];
        let mut block = InputBlock::new(&mut samples, &mut flags);
        assert_eq!(
            stream.exchange(&vec![1.; out], &mut block),
            Err(FakeError::BlockSize)
        );
    }
    assert!(!stream.has_pending_input(1));
}

#[test]
fn rejects_an_unrepresentable_delay_before_allocating_history() {
    let mut backend = common::loopback();
    backend.connections[0].delay_frames = usize::MAX;

    assert!(matches!(
        backend.prepare(&common::settings().stream, STEREO),
        Err(PrepareError::Backend(FakeError::DelayTooLong))
    ));
}
