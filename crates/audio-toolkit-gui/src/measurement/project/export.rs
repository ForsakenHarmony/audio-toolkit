use super::MeasurementWorkspace;
use crate::capture::{Analysis, Row};
use audio_toolkit_analysis::{write_frd, Measurement};
use gpui::{actions, AppContext, Context, PromptLevel, Window};
use std::io::{self, BufWriter, Write};
use std::path::Path;
use std::sync::Arc;
use tempfile::NamedTempFile;

actions!(measurement, [ExportFrd]);

impl MeasurementWorkspace {
    pub(in crate::measurement) fn export_selection(&self) -> Option<(usize, &Arc<Measurement>)> {
        let &[id] = self.project.selected_ids() else {
            return None;
        };
        if self.project.busy() || self.cursor() != Row::Sweep(id) {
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
        let Some((id, measurement)) = self.export_selection() else {
            return;
        };
        let measurement = Arc::clone(measurement);
        let name = self.project.label(id);
        let filename = format!("Sweep {}.frd", id + 1);
        let directory = std::env::home_dir().unwrap_or_default();
        let destination = cx.prompt_for_new_path(&directory, Some(&filename));
        cx.spawn_in(window, async move |_, cx| {
            let result = match destination.await {
                Ok(Ok(Some(path))) => {
                    cx.background_spawn(async move {
                        save_frd(&path, &name, &measurement)
                            .map_err(|error| format!("{}\n{error}", path.display()))
                    })
                    .await
                }
                Ok(Ok(None)) | Err(_) => return,
                Ok(Err(error)) => Err(error.to_string()),
            };
            if let Err(error) = result {
                let _ = cx
                    .prompt(
                        PromptLevel::Critical,
                        "Could not export FRD",
                        Some(&error),
                        &["OK"],
                    )
                    .await;
            }
        })
        .detach();
    }
}

fn save_frd(path: &Path, name: &str, measurement: &Measurement) -> io::Result<()> {
    let mut file = NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
    {
        let mut writer = BufWriter::new(file.as_file_mut());
        write_frd(&mut writer, name, measurement.transfer_function())?;
        writer.flush()?;
    }
    file.persist(path)?;
    Ok(())
}
