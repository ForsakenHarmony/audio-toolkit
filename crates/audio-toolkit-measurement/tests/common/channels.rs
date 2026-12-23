use audio_toolkit_measurement::{Channel, FakeBackend, FakeConnection, SweepCaptureSettings};

use super::common::{loopback, settings};

pub fn microphone_and_loopback() -> (SweepCaptureSettings, FakeBackend) {
    let mut request = settings();
    request.inputs.push(Channel {
        index: 0,
        description: "Line in".into(),
    });

    let mut backend = loopback();
    backend.connections.push(FakeConnection {
        output: 2,
        input: 0,
        delay_frames: 3,
        impulse: vec![0.5],
    });

    (request, backend)
}
