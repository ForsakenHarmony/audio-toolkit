//! Render the same root view used by the demo without opening a native window.
//! Run `cargo run -p audio-toolkit-demo --example capture_workspace -- 1440 900 target/native.png`.
//! The PNG uses 2× scale. Its JSON sidecar reports logical pixels.
//! Pass just an output directory to capture the default and minimum sizes for PRs.

#[path = "../../audio-toolkit-shell/examples/common/screenshots.rs"]
mod screenshots;

use std::{
    cell::RefCell,
    env,
    error::Error,
    fs,
    path::{Path, PathBuf},
    rc::Rc,
};

use audio_toolkit_demo::AudioToolkitApp;
use gpui::{px, size, AppContext};
use serde_json::{json, Map};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if let [output] = args.as_slice() {
        return screenshots::capture("demo", Path::new(output), |window, cx| {
            cx.new(|cx| AudioToolkitApp::for_visual_test(window, cx))
        });
    }
    let [width, height, output] = args.as_slice() else {
        return Err("Usage: capture_workspace OUTPUT_DIR | WIDTH HEIGHT OUTPUT.png".into());
    };
    let width: u16 = width.to_str().ok_or("Invalid width")?.parse()?;
    let height: u16 = height.to_str().ok_or("Invalid height")?.parse()?;
    let output = PathBuf::from(output);
    if width == 0 || height == 0 || output.extension().is_none_or(|ext| ext != "png") {
        return Err("Expected positive logical dimensions and a .png output path".into());
    }

    let mut cx = screenshots::headless();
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
