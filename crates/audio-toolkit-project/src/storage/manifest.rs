use super::{
    arrays::{Array, Reader, Writer},
    recording::Audio,
};
use crate::{
    Analysis, AudioRouting, MeasurementDetails, MeasurementId, ProjectAudio, ProjectData,
    RecordingId, RoutedChannel, SnapshotId, Source,
};
use anyhow::{ensure, Context, Result};
use audio_toolkit_analysis::{AnalysisError, Measurement, SweepAnalysis};
use redb::{ReadableTable, ReadableTableMetadata};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::{Arc, Weak},
};

const FORMAT: &str = "audio-toolkit";
const VERSION: u64 = 1;
const MAX_MANIFEST: usize = 16 * 1024 * 1024;

#[derive(Deserialize)]
struct Header {
    format: String,
    version: u64,
}

#[derive(Serialize, Deserialize)]
struct Manifest {
    format: String,
    version: u64,
    snapshot: SnapshotId,
    rate_hz: u32,
    routing: Option<Routing>,
    next_recording: usize,
    next_measurement: usize,
    recordings: Vec<Audio>,
    measurements: Vec<Entry>,
}

// The manifest already carries the rate, including for projects without a route.
#[derive(Serialize, Deserialize)]
struct Routing {
    host: String,
    input: Option<RoutedChannel>,
    output: Option<RoutedChannel>,
}

impl Manifest {
    fn validate(&self) -> Result<()> {
        ensure!(self.rate_hz > 0, "invalid sample rate");
        ensure!(
            self.snapshot.revision <= i64::MAX as u64 && !self.snapshot.project.is_nil(),
            "invalid snapshot"
        );
        ensure!(
            self.next_recording <= isize::MAX as usize
                && self.next_measurement <= isize::MAX as usize,
            "invalid ID counter"
        );
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
struct Entry {
    id: MeasurementId,
    name: Option<String>,
    details: MeasurementDetails,
    source: Link,
}

#[derive(Serialize, Deserialize)]
enum Link {
    Sweep {
        recording: RecordingId,
        settings: SweepAnalysis,
        original_calibration: Option<crate::Calibration>,
        version: u32,
        analysis: Status,
    },
    Live {
        recording: RecordingId,
        measurement: u16,
        reference: u16,
    },
    Average(Vec<MeasurementId>),
}

#[derive(Serialize, Deserialize)]
enum Status {
    Pending,
    Failed(AnalysisError),
    Complete { transfer: Array, impulse: Array },
}

/// Recording IDs are immutable within one editing session. Reanalysis can
/// replace a result under the same measurement ID, so track its allocation too.
#[derive(Default)]
pub(super) struct Index {
    pub next_id: u32,
    recordings: HashMap<RecordingId, Audio>,
    results: HashMap<MeasurementId, (Weak<Measurement>, [Array; 2])>,
}

impl Index {
    pub fn save(&self, project: &ProjectData, writer: &mut Writer) -> Result<(Vec<u8>, Self)> {
        let mut next = Self::default();
        for (&id, recording) in &project.recordings {
            let audio = match self.recordings.get(&id) {
                Some(audio) => audio.clone(),
                None => Audio::save(id, recording, writer)?,
            };
            next.recordings.insert(id, audio);
        }
        let mut measurements = Vec::new();
        for entry in project.measurements() {
            let id = entry.id;
            let source = match &entry.source {
                Source::Average(ids) => Link::Average(ids.clone()),
                Source::Live {
                    recording,
                    measurement,
                    reference,
                } => Link::Live {
                    recording: *recording,
                    measurement: *measurement,
                    reference: *reference,
                },
                Source::Sweep(sweep) => Link::Sweep {
                    recording: sweep.recording,
                    settings: sweep.settings,
                    original_calibration: sweep.original_calibration.clone(),
                    version: sweep.version,
                    analysis: match &sweep.analysis {
                        Analysis::Pending => Status::Pending,
                        Analysis::Failed(error) => Status::Failed(error.clone()),
                        Analysis::Complete(result) => {
                            let weak = Arc::downgrade(result);
                            let [transfer, impulse] = match self.results.get(&id) {
                                Some((last, arrays)) if weak.ptr_eq(last) => *arrays,
                                _ => [
                                    writer.write(result.transfer_function())?,
                                    writer.write(result.impulse())?,
                                ],
                            };
                            next.results.insert(id, (weak, [transfer, impulse]));
                            Status::Complete { transfer, impulse }
                        }
                    },
                },
            };
            measurements.push(Entry {
                id,
                name: entry.name.clone(),
                details: entry.details.clone(),
                source,
            });
        }
        for (id, audio) in &self.recordings {
            if !next.recordings.contains_key(id) {
                for array in audio.arrays() {
                    array.remove(&mut writer.table)?;
                }
            }
        }
        for (id, (weak, arrays)) in &self.results {
            if !next
                .results
                .get(id)
                .is_some_and(|(new, _)| weak.ptr_eq(new))
            {
                for array in arrays {
                    array.remove(&mut writer.table)?;
                }
            }
        }
        next.next_id = writer.next_id;
        let manifest = Manifest {
            format: FORMAT.into(),
            version: VERSION,
            snapshot: project.id(),
            rate_hz: project.sample_rate(),
            routing: project.routing().map(|route| Routing {
                host: route.host.clone(),
                input: route.input.clone(),
                output: route.output.clone(),
            }),
            next_recording: project.next_recording,
            next_measurement: project.next_measurement,
            recordings: project
                .recordings
                .keys()
                .map(|id| next.recordings[id].clone())
                .collect(),
            measurements,
        };
        manifest.validate()?;
        let json = serde_json::to_vec(&manifest)?;
        ensure!(json.len() <= MAX_MANIFEST, "project manifest too large");
        Ok((json, next))
    }
}

fn parse(tx: &redb::ReadTransaction) -> Result<Manifest> {
    let table = tx.open_table(super::MANIFEST)?;
    let value = table.get("manifest")?.context("missing project manifest")?;
    let bytes = value.value();
    ensure!(bytes.len() <= MAX_MANIFEST, "project manifest too large");
    let header: Header = serde_json::from_slice(bytes)?;
    ensure!(header.format == FORMAT, "not an Audio Toolkit project");
    ensure!(
        header.version == VERSION,
        super::FileError::UnsupportedVersion {
            version: header.version,
            min: 1,
            max: VERSION
        }
    );
    ensure!(table.len()? == 1, "expected one manifest");
    let manifest: Manifest = serde_json::from_slice(bytes)?;
    manifest.validate()?;
    Ok(manifest)
}

pub(super) fn snapshot(tx: &redb::ReadTransaction) -> Result<SnapshotId> {
    Ok(parse(tx)?.snapshot)
}

pub(super) fn load(tx: &redb::ReadTransaction) -> Result<(ProjectData, Index)> {
    let mut manifest = parse(tx)?;
    let mut reader = Reader::new(tx.open_table(super::arrays::TABLE)?)?;
    let mut project = ProjectData {
        audio: match manifest.routing {
            Some(route) => ProjectAudio::Routed(AudioRouting {
                host: route.host,
                rate_hz: manifest.rate_hz,
                input: route.input,
                output: route.output,
            }),
            None => ProjectAudio::Unrouted(manifest.rate_hz),
        },
        next_recording: manifest.next_recording,
        ..ProjectData::default()
    };
    let mut index = Index::default();
    for audio in manifest.recordings {
        ensure!(
            audio.id.0 < manifest.next_recording && !project.recordings.contains_key(&audio.id),
            "invalid recording ID"
        );
        project
            .recordings
            .insert(audio.id, audio.load(&mut reader)?);
        index.recordings.insert(audio.id, audio);
    }

    // IDs increase at creation. Rebuild in that order so add_average checks
    // every edge against an earlier result, independent of display order.
    let order: HashMap<_, _> = manifest
        .measurements
        .iter()
        .enumerate()
        .map(|(i, m)| (m.id, i))
        .collect();
    ensure!(
        order.len() == manifest.measurements.len(),
        "duplicate measurement ID"
    );
    manifest.measurements.sort_unstable_by_key(|m| m.id);
    for entry in manifest.measurements {
        let id = entry.id;
        ensure!(id.0 < manifest.next_measurement, "invalid measurement ID");
        project.next_measurement = id.0;
        match entry.source {
            Link::Average(ids) => {
                project.add_average(ids)?;
            }
            Link::Live {
                recording,
                measurement,
                reference,
            } => {
                project.add_live(recording, measurement, reference)?;
            }
            Link::Sweep {
                recording,
                settings,
                version,
                analysis,
                original_calibration,
            } => {
                project.add_sweep_with_calibration(recording, settings, original_calibration)?;
                let analysis = match analysis {
                    Status::Pending => Analysis::Pending,
                    Status::Failed(error) => Analysis::Failed(error),
                    Status::Complete { transfer, impulse } => {
                        let result = Arc::new(Measurement::from_traces(
                            project.sweep_audio(id)?.clone(),
                            settings.response_input_index,
                            reader.read(transfer)?,
                            reader.read(impulse)?,
                        )?);
                        if version == SweepAnalysis::VERSION {
                            ensure!(result.has_native_traces(), "inconsistent sweep traces");
                        } else {
                            // Other algorithms may use a different grid.
                            ensure!(
                                result.transfer_function().iter().all(|p| p.hz > 0.)
                                    && result
                                        .transfer_function()
                                        .windows(2)
                                        .all(|p| p[0].hz < p[1].hz)
                                    && result
                                        .impulse()
                                        .windows(2)
                                        .all(|p| p[0].seconds < p[1].seconds),
                                "invalid trace coordinates"
                            );
                        }
                        index
                            .results
                            .insert(id, (Arc::downgrade(&result), [transfer, impulse]));
                        Analysis::Complete(result)
                    }
                };
                let sweep = project.sweep_mut(id)?;
                sweep.version = version;
                sweep.analysis = analysis;
            }
        }
        project.rename(id, entry.name)?;
        project.set_details(id, entry.details)?;
    }
    project.measurements.sort_by_key(|id, _| order[id]);
    project.next_measurement = manifest.next_measurement;
    project.id = manifest.snapshot;
    index.next_id = reader.next_id;
    reader.finish()?;
    Ok((project, index))
}
