use super::MeasurementWorkspace;
use crate::{capture::Analysis, ProjectWindows};
use audio_toolkit_analysis::{write_frd, Measurement};
use futures_util::FutureExt;
use gpui::{actions, App, Context, PromptLevel, Task, Window};
use std::io::{self, BufWriter, Write};
use std::path::Path;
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
        let measurement = Arc::clone(measurement);
        let name = self.project.label(id);
        let directory = std::env::home_dir().unwrap_or_default();
        cx.global_mut::<ProjectWindows>().exporting_frd = true;

        // VituixCAD can interpret any number in the filename as an off-axis angle.
        let destination = cx.prompt_for_new_path(&directory, Some("Sweep.frd"));
        let executor = cx.background_executor().clone();
        let export = destination
            .map(move |choice| {
                match choice {
                    Ok(Ok(Some(path))) => executor.spawn(async move {
                        save_frd(&path, &name, &measurement)
                            .map_err(|error| format!("{}\n{error}", path.display()))
                    }),
                    Ok(Ok(None)) | Err(_) => Task::ready(Ok(())),
                    Ok(Err(error)) => Task::ready(Err(error.to_string())),
                }
                .shared()
            })
            .shared();

        // The last window may already be gone. Join only accepted writes here
        // because GPUI limits asynchronous shutdown handlers to 200 ms.
        let pending = export.clone();
        let guard = App::on_app_quit(cx, move |cx| {
            if let Some(write) = pending.clone().now_or_never() {
                if let Err(error) = cx.foreground_executor().block_on(write) {
                    eprintln!("Could not export FRD during shutdown\n{error}");
                }
            }
            std::future::ready(())
        });
        let owner = window.window_handle();
        App::spawn(cx, async move |cx| {
            let write = export.await;
            let result = write.await;
            drop(guard);
            cx.update(|cx| cx.global_mut::<ProjectWindows>().exporting_frd = false);
            if let Err(error) = result {
                report_export_error(owner, &error, cx).await;
            }
        })
        .detach();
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

fn save_frd(path: &Path, name: &str, measurement: &Measurement) -> io::Result<()> {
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
    file.persist(path)?;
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
