mod file;
mod prompt;

use super::MeasurementWorkspace;
use crate::{capture::Analysis, ProjectWindows};
use audio_toolkit_analysis::{write_frd, Measurement};
use file::write_file;
use futures_util::FutureExt;
use gpui::{actions, App, Context, PromptLevel, Task, Window};
use prompt::{prompt, report_export_error};
use std::future::Future;
use std::path::PathBuf;
use std::sync::Arc;

actions!(measurement, [ExportFrd]);

impl MeasurementWorkspace {
    pub(in crate::measurement) fn export_selection(
        &self,
        cx: &App,
    ) -> Option<(usize, &Arc<Measurement>)> {
        let &[id] = self.project.selected_ids() else {
            return None;
        };
        if self.project.busy() || cx.global::<ProjectWindows>().exporting_frd {
            return None;
        }
        match self.project.sweep(id).analysis() {
            Analysis::Complete(measurement) => Some((id, measurement)),
            _ => None,
        }
    }

    pub(in crate::measurement) fn export_frd(
        &mut self,
        _: &ExportFrd,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((id, measurement)) = self.export_selection(cx) else {
            return;
        };
        let export = FrdExport {
            name: self.project.label(id),
            measurement: Arc::clone(measurement),
        };
        let directory = std::env::home_dir().unwrap_or_default();
        cx.global_mut::<ProjectWindows>().exporting_frd = true;

        // VituixCAD can interpret any number in the filename as an off-axis angle.
        let destination = cx
            .prompt_for_new_path(&directory, Some("Sweep.frd"))
            .map(|choice| {
                choice
                    .unwrap_or(Ok(None))
                    .map_err(|error| error.to_string())
            });
        // GPUI returns only the path. A file can appear after the chooser's
        // overwrite check, and macOS can shorten a repeated extension.
        let save = export.save_after(destination, false, cx);
        let owner = window.window_handle();
        App::spawn(cx, async move |cx| {
            let result = match save.await {
                Ok(Some(path)) => export.confirm_replace(owner, path, cx).await,
                result => result,
            };
            drop(export);
            // GPUI can display only one fallback alert per window. Keep a
            // second error from replacing one that moved to another project.
            if let Err(error) = result {
                report_export_error(owner, &error, cx).await;
            }
            cx.update(|cx| cx.global_mut::<ProjectWindows>().exporting_frd = false);
        })
        .detach();
    }
}

#[derive(Clone)]
struct FrdExport {
    name: String,
    measurement: Arc<Measurement>,
}

type SaveResult = Result<Option<PathBuf>, String>;

impl FrdExport {
    async fn confirm_replace(
        &self,
        owner: gpui::AnyWindowHandle,
        path: PathBuf,
        cx: &mut gpui::AsyncApp,
    ) -> SaveResult {
        crate::measurement::AudioAccess::wait_for_capture(owner, cx).await;
        let detail = path.display().to_string();
        let save = owner
            .update(cx, |_, window, cx| {
                let confirmation = prompt(
                    window,
                    cx,
                    PromptLevel::Warning,
                    "Replace the existing file?",
                    &detail,
                    &["Cancel", "Replace"],
                );
                self.save_after(
                    confirmation.map(move |answer| Ok((answer == Some(1)).then_some(path))),
                    true,
                    cx,
                )
            })
            .map_err(|_| format!("Could not confirm replacement of {detail}"))?;
        save.await
    }

    // A returned path needs explicit confirmation before we can replace it.
    fn save_after(
        &self,
        destination: impl Future<Output = SaveResult> + 'static,
        replace: bool,
        cx: &mut App,
    ) -> impl Future<Output = SaveResult> + 'static {
        let export = self.clone();
        let executor = cx.background_executor().clone();
        let pending = destination
            .map(move |choice| {
                match choice {
                    Ok(Some(path)) => executor.spawn(async move {
                        if !replace && path.symlink_metadata().is_ok_and(|entry| !entry.is_dir()) {
                            return Ok(Some(path));
                        }
                        write_file(&path, replace, |writer| {
                            write_frd(writer, &export.name, export.measurement.transfer_function())
                        })
                        .map(|()| None)
                        .map_err(|error| format!("{}\n{error}", path.display()))
                    }),
                    other => Task::ready(other),
                }
                .shared()
            })
            .shared();

        // The last window may already be gone. Join only accepted writes here
        // because GPUI limits asynchronous shutdown handlers to 200 ms.
        let on_quit = pending.clone();
        let guard = App::on_app_quit(cx, move |cx| {
            if let Some(write) = on_quit.clone().now_or_never() {
                if let Err(error) = cx.foreground_executor().block_on(write) {
                    eprintln!("Could not export FRD during shutdown\n{error}");
                }
            }
            std::future::ready(())
        });
        async move {
            let write = pending.await;
            let result = write.await;
            drop(guard);
            result
        }
    }
}
