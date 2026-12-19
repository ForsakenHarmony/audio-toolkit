fn main() {
    gpui_platform::application()
        .with_quit_mode(gpui::QuitMode::LastWindowClosed)
        .run(audio_toolkit_gui::open_main_window);
}
