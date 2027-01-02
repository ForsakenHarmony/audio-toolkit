use crate::ProjectError;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Keep all nine fractional digits when a project passes through a host
/// whose SystemTime has lower resolution (100 ns on Windows).
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct CaptureTime {
    secs_since_epoch: u64,
    nanos_since_epoch: u32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    before_epoch: bool,
}

impl From<SystemTime> for CaptureTime {
    fn from(time: SystemTime) -> Self {
        let offset = time.duration_since(UNIX_EPOCH);
        let duration = offset.unwrap_or_else(|error| error.duration());
        Self {
            secs_since_epoch: duration.as_secs(),
            nanos_since_epoch: duration.subsec_nanos(),
            before_epoch: time < UNIX_EPOCH,
        }
    }
}

impl CaptureTime {
    pub(crate) fn system_time(self) -> Result<SystemTime, ProjectError> {
        if self.nanos_since_epoch >= 1_000_000_000 {
            return Err(ProjectError::InvalidCaptureTime);
        }
        let duration = Duration::new(self.secs_since_epoch, self.nanos_since_epoch);
        if self.before_epoch {
            UNIX_EPOCH.checked_sub(duration)
        } else {
            UNIX_EPOCH.checked_add(duration)
        }
        .ok_or(ProjectError::InvalidCaptureTime)
    }
}
