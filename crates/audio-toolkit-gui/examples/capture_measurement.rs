//! Capture the empty Measurement workspace at the default and minimum window sizes.
#[path = "../../audio-toolkit-shell/examples/common/screenshots.rs"]
mod screenshots;

use std::{env, error::Error, path::Path};

fn main() -> Result<(), Box<dyn Error>> {
    let output = env::args_os()
        .nth(1)
        .ok_or("Usage: capture_measurement OUTPUT_DIR")?;
    screenshots::capture(
        "measurement",
        Path::new(&output),
        audio_toolkit_gui::measurement_workspace,
    )
}
