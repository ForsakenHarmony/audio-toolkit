//! Shared by the two workspace examples. Only examples need GPUI test support.
use std::{error::Error, fs, path::Path, sync::Arc};

use audio_toolkit_shell::{default_window_size, minimum_window_size};
use gpui::{App, Entity, HeadlessAppContext, Render, Window};

pub fn headless() -> HeadlessAppContext {
    HeadlessAppContext::with_platform(
        gpui_platform::current_text_system(),
        Arc::new(()),
        gpui_platform::current_headless_renderer,
    )
}

pub fn capture<V: Render + 'static>(
    workspace: &str,
    output: &Path,
    build: impl Fn(&mut Window, &mut App) -> Entity<V>,
) -> Result<(), Box<dyn Error>> {
    fs::create_dir_all(output)?;
    for (name, dimensions) in [
        ("default", default_window_size()),
        ("minimum", minimum_window_size()),
    ] {
        let mut cx = headless();
        let window = cx.open_window(dimensions, &build)?;
        cx.run_until_parked();
        let image = cx.capture_screenshot(window.into())?;
        image.save(output.join(format!("{workspace}-{name}.png")))?;
    }
    Ok(())
}
