pub(super) const DESCRIBE_INPUT: &str = "describe input device";
pub(super) const OPEN_INPUT: &str = "open input";
pub(super) const START_INPUT: &str = "start input";
pub(super) const RECORD_INPUT: &str = "record input";
pub(super) const RECHECK_INPUT: &str = "recheck input";
pub(super) const LIST_INPUT_MODES: &str = "list input modes";
pub(super) const DESCRIBE_OUTPUT: &str = "describe output device";
pub(super) const OPEN_OUTPUT: &str = "open output";
pub(super) const START_OUTPUT: &str = "start output";
pub(super) const PLAY_OUTPUT: &str = "play output";
pub(super) const RECHECK_OUTPUT: &str = "recheck output";
pub(super) const LIST_OUTPUT_MODES: &str = "list output modes";
pub(super) const QUERY_INPUT_BUFFER: &str = "query input buffer size";
pub(super) const QUERY_OUTPUT_BUFFER: &str = "query output buffer size";

pub(super) fn summary(operation: &str, kind: cpal::ErrorKind) -> String {
    use cpal::ErrorKind;

    let side = match operation {
        DESCRIBE_INPUT | OPEN_INPUT | START_INPUT | RECORD_INPUT | RECHECK_INPUT
        | LIST_INPUT_MODES | QUERY_INPUT_BUFFER => "Input",
        DESCRIBE_OUTPUT | OPEN_OUTPUT | START_OUTPUT | PLAY_OUTPUT | RECHECK_OUTPUT
        | LIST_OUTPUT_MODES | QUERY_OUTPUT_BUFFER => "Output",
        _ => "Audio",
    };
    match kind {
        ErrorKind::HostUnavailable => "Audio host unavailable".into(),
        ErrorKind::DeviceNotAvailable => format!("{side} device unavailable"),
        ErrorKind::DeviceBusy => format!("{side} device busy"),
        ErrorKind::DeviceChanged => format!("{side} device changed"),
        ErrorKind::StreamInvalidated => format!("{side} stream invalidated"),
        ErrorKind::UnsupportedConfig => format!("{side} setup unsupported"),
        ErrorKind::PermissionDenied => format!("{side} access denied"),
        ErrorKind::Xrun => "Audio overrun or underrun".into(),
        _ => format!("{side} driver error"),
    }
}
