//! Render the same root view used by the desktop app without opening a native window.
//! Run `cargo run -p audio-toolkit-gui --example capture_workspace -- 1440 900 target/native.png`.
//! The PNG uses 2× scale. Its JSON sidecar reports logical pixels.

use std::{cell::RefCell, env, error::Error, fs, path::PathBuf, rc::Rc, sync::Arc};

use audio_toolkit_gui::AudioToolkitApp;
use gpui::{px, size, AppContext, HeadlessAppContext};
use serde_json::{json, Map};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [width, height, output] = args.as_slice() else {
        return Err("Usage: capture_workspace WIDTH HEIGHT OUTPUT.png".into());
    };
    let width: u16 = width.to_str().ok_or("Invalid width")?.parse()?;
    let height: u16 = height.to_str().ok_or("Invalid height")?.parse()?;
    let output = PathBuf::from(output);
    if width == 0 || height == 0 || output.extension().is_none_or(|ext| ext != "png") {
        return Err("Expected positive logical dimensions and a .png output path".into());
    }

    let mut cx = HeadlessAppContext::with_platform(
        gpui_platform::current_text_system(),
        Arc::new(()),
        gpui_platform::current_headless_renderer,
    );
    let layout = Rc::new(RefCell::new(Map::new()));
    let observer = layout.clone();
    let window = cx.open_window(size(px(width.into()), px(height.into())), |window, cx| {
        cx.new(|cx| {
            AudioToolkitApp::for_visual_test(window, cx).with_layout_observer(
                move |name, bounds| {
                    observer.borrow_mut().insert(
                        name.to_owned(),
                        json!({
                            "x": f32::from(bounds.origin.x),
                            "y": f32::from(bounds.origin.y),
                            "width": f32::from(bounds.size.width),
                            "height": f32::from(bounds.size.height),
                        }),
                    );
                },
            )
        })
    })?;
    cx.run_until_parked();
    let image = cx.capture_screenshot(window.into())?;
    if image.dimensions() != (2 * u32::from(width), 2 * u32::from(height)) {
        return Err("Expected a 2× render of the requested logical dimensions".into());
    }
    if !layout.borrow().contains_key("workspace") {
        return Err("GPUI did not report workspace bounds".into());
    }
    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent)?;
    }
    image.save(&output)?;
    fs::write(
        output.with_extension("json"),
        serde_json::to_vec_pretty(&*layout.borrow())?,
    )?;
    Ok(())
}
