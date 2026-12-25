use futures_util::future::{select, Either};
use gpui::{App, PromptLevel, Window};
use std::future::Future;

pub(super) fn prompt(
    window: &mut Window,
    cx: &mut App,
    level: PromptLevel,
    message: &str,
    detail: &str,
    buttons: &[&str],
) -> impl Future<Output = Option<usize>> + 'static {
    let owner = window.window_handle().window_id();
    let (signal, closed) = futures_channel::oneshot::channel::<()>();
    let mut signal = Some(signal);
    let subscription = cx.on_window_closed(move |_, id| {
        if id == owner {
            drop(signal.take());
        }
    });
    let answer = window.prompt(level, message, Some(detail), buttons, cx);
    async move {
        // Windows cancels the dialog if we drop the answer. A macOS sheet
        // can stay unanswered indefinitely after its window closes.
        let result = select(answer, closed).await;
        drop(subscription);
        match result {
            Either::Left((answer, _)) => answer.ok(),
            Either::Right(_) => None,
        }
    }
}

pub(super) async fn report_export_error(
    owner: gpui::AnyWindowHandle,
    error: &str,
    cx: &mut gpui::AsyncApp,
) {
    let mut tried = Vec::new();
    let mut target = Some(owner);
    while let Some(handle) = target {
        crate::measurement::AudioAccess::wait_for_capture(handle, cx).await;
        let response = handle.update(cx, |_, window, cx| {
            prompt(
                window,
                cx,
                PromptLevel::Critical,
                "Could not export FRD",
                error,
                &["OK"],
            )
        });
        if let Ok(answer) = response {
            if answer.await.is_some() {
                return;
            }
        }
        tried.push(handle);
        target = cx.update(|cx| {
            cx.active_window()
                .into_iter()
                .chain(cx.windows())
                .find(|window| !tried.contains(window))
        });
    }
    eprintln!("Could not export FRD\n{error}");
}
