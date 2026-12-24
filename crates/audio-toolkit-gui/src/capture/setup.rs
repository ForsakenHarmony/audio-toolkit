use audio_toolkit_measurement::SweepSettings;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Devices {
    Fake(usize),
    Hardware(Hardware),
}

impl Default for Devices {
    fn default() -> Self {
        Self::Fake(0)
    }
}

/// Indices into the current CPAL discovery snapshot. Clear them on rescan.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Hardware {
    pub host: usize,
    pub separate: bool,
    pub input: Option<usize>,
    pub output: Option<usize>,
}

impl Hardware {
    fn same_input_device(self, other: Self) -> bool {
        self.host == other.host && self.input == other.input
    }
}

#[derive(Default, Clone, Copy, PartialEq)]
pub struct Setup {
    pub devices: Devices,
    pub input: u16,
    pub output: u16,
    pub rate: usize,
    pub sweep: SweepSettings,
}

impl Setup {
    pub const RATES: [(&str, u32); 6] = [
        ("48 kHz", 48_000),
        ("44.1 kHz", 44_100),
        ("88.2 kHz", 88_200),
        ("96 kHz", 96_000),
        ("176.4 kHz", 176_400),
        ("192 kHz", 192_000),
    ];

    pub fn select_devices(&mut self, devices: Devices) {
        if let (Devices::Hardware(old), Devices::Hardware(new)) = (self.devices, devices) {
            if !old.same_input_device(new) {
                self.input = 0;
            }
            if old.host != new.host || old.output != new.output {
                self.output = 0;
            }
        } else if self.devices != devices {
            self.input = 0;
            self.output = 0;
        }
        self.devices = devices;
    }

    pub fn same_input(self, other: Self) -> bool {
        let same_device = match (self.devices, other.devices) {
            (Devices::Hardware(a), Devices::Hardware(b)) => a.same_input_device(b),
            _ => self.devices == other.devices,
        };
        same_device && self.input == other.input
    }

    pub fn rate_hz(self) -> u32 {
        Self::RATES[self.rate].1
    }

    pub(super) fn route_summary(self, source: &str) -> String {
        format!(
            "{source} · {} · Out {} → In {}",
            audio_toolkit_plots::format_hz(self.rate_hz() as f32),
            self.output + 1,
            self.input + 1,
        )
    }

    pub fn stimulus(self) -> audio_toolkit_measurement::Sweep {
        self.sweep
            .generator(self.rate_hz())
            .expect("valid panel settings")
            .sweep()
    }

    pub fn duration_seconds(self) -> f32 {
        let signal = self.stimulus();
        signal.frames() as f32 / signal.rate_hz() as f32
    }
}
