use super::MeasurementWorkspace;
use crate::{capture::Analysis, ProjectWindows};
use audio_toolkit_analysis::{write_frd, Measurement};
use futures_util::FutureExt;
use gpui::{actions, App, Context, PromptLevel, Task, Window};
use std::future::Future;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tempfile::NamedTempFile;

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
        match &self.project.sweep(id).analysis {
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
        // GPUI on macOS can shorten "Woofer.frd.frd" to "Woofer.frd" after
        // the native panel has checked for an existing file.
        let save = export.save_after(destination, !cfg!(target_os = "macos"), cx);
        let owner = window.window_handle();
        App::spawn(cx, async move |cx| {
            let result = match save.await {
                Ok(Some(path)) => export.confirm_replace(owner, path, cx).await,
                result => result,
            };
            cx.update(|cx| cx.global_mut::<ProjectWindows>().exporting_frd = false);
            if let Err(error) = result {
                report_export_error(owner, &error, cx).await;
            }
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
        let detail = path.display().to_string();
        let save = owner
            .update(cx, |_, window, cx| {
                let confirmation = window.prompt(
                    PromptLevel::Warning,
                    "Replace the existing file?",
                    Some(&detail),
                    &["Cancel", "Replace"],
                    cx,
                );
                self.save_after(
                    confirmation.map(move |answer| Ok((answer == Ok(1)).then_some(path))),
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
                        save_frd(&path, &export.name, &export.measurement, replace)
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

async fn report_export_error(owner: gpui::AnyWindowHandle, error: &str, cx: &mut gpui::AsyncApp) {
    // The exporting project may have closed while another window stayed open.
    let others = cx.update(|cx| cx.active_window().into_iter().chain(cx.windows()));
    for handle in std::iter::once(owner).chain(others) {
        let prompt = handle.update(cx, |_, window, cx| {
            window.prompt(
                PromptLevel::Critical,
                "Could not export FRD",
                Some(error),
                &["OK"],
                cx,
            )
        });
        if let Ok(answer) = prompt {
            // Dropping the receiver cancels the native dialog on Windows.
            let _ = answer.await;
            return;
        }
    }
    eprintln!("Could not export FRD\n{error}");
}

fn save_frd(path: &Path, name: &str, measurement: &Measurement, replace: bool) -> io::Result<()> {
    let directory = path.parent().unwrap_or(Path::new("."));
    #[cfg(unix)]
    let (mut file, permissions) = export_file(directory, path)?;
    #[cfg(not(unix))]
    let mut file = NamedTempFile::new_in(directory)?;
    {
        let mut writer = BufWriter::new(file.as_file_mut());
        write_frd(&mut writer, name, measurement.transfer_function())?;
        writer.flush()?;
    }
    #[cfg(unix)]
    if let Some(permissions) = permissions {
        file.as_file().set_permissions(permissions)?;
    }
    if replace {
        file.persist(path)?;
    } else {
        file.persist_noclobber(path)?;
    }
    Ok(())
}

#[cfg(unix)]
fn export_file(
    directory: &Path,
    path: &Path,
) -> io::Result<(NamedTempFile, Option<std::fs::Permissions>)> {
    use std::fs::Permissions;
    use std::os::unix::fs::PermissionsExt;

    match path.metadata() {
        Ok(metadata) => {
            let file = NamedTempFile::new_in(directory)?;
            let mode = metadata.permissions().mode() & 0o777;
            Ok((file, Some(Permissions::from_mode(mode))))
        }
        // Let the umask set the mode just as it would for a new regular file.
        Err(error) if error.kind() == io::ErrorKind::NotFound => tempfile::Builder::new()
            .permissions(Permissions::from_mode(0o666))
            .tempfile_in(directory)
            .map(|file| (file, None)),
        Err(error) => Err(error),
    }
}
