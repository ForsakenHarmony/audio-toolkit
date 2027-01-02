use super::arrays::{Array, Reader, Writer};
use crate::{CaptureTime, Recording, RecordingEntry, RecordingId};
use anyhow::{ensure, Result};
use audio_toolkit_measurement::{
    Channel, DuplexConfig, DuplexInfo, InputRecording, RecordedInput, StreamInfo, Sweep,
    SweepPlayback, SweepRecording, SweepSettings,
};
use serde::{Deserialize, Serialize};

// Version 1 fixes the sweep duration and frequency limits. A configurable
// sweep needs a new schema and a reader for these original settings.
const _: () = assert!(Sweep::SECONDS == 5 && Sweep::START_HZ == 20.);

fn check_v1_sweep(sweep: Sweep) -> Result<()> {
    ensure!(
        sweep.end_hz() == (0.45 * f64::from(sweep.rate_hz())).min(20_000.),
        "sweep band differs from project format version 1"
    );
    Ok(())
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Audio {
    pub id: RecordingId,
    captured_at: CaptureTime,
    frames: usize,
    inputs: Vec<Input>,
    acquisition: Acquisition,
}

#[derive(Clone, Serialize, Deserialize)]
struct Input {
    channel: Channel,
    samples: Array,
    reached_full_scale: bool,
    truncated: bool,
}

#[derive(Clone, Serialize, Deserialize)]
enum Acquisition {
    Sweep {
        config: DuplexConfig,
        streams: Box<DuplexInfo>,
        output: Channel,
        settings: SweepSettings,
        playback: Array,
    },
    Inputs {
        host: String,
        device: String,
        stream: StreamInfo,
    },
}

impl Audio {
    pub fn arrays(&self) -> impl Iterator<Item = Array> + '_ {
        let playback = match self.acquisition {
            Acquisition::Sweep { playback, .. } => Some(playback),
            Acquisition::Inputs { .. } => None,
        };
        self.inputs
            .iter()
            .map(|input| input.samples)
            .chain(playback)
    }

    pub fn save(id: RecordingId, recording: &RecordingEntry, writer: &mut Writer) -> Result<Self> {
        let (inputs, acquisition) = match &recording.audio {
            Recording::Sweep(sweep) => {
                check_v1_sweep(sweep.playback().sweep)?;
                (
                    sweep.inputs(),
                    Acquisition::Sweep {
                        config: sweep.config().clone(),
                        streams: Box::new(sweep.streams().clone()),
                        output: sweep.playback().output.clone(),
                        settings: sweep.playback().sweep.settings(),
                        playback: writer.write(&sweep.playback().samples)?,
                    },
                )
            }
            Recording::Inputs(live) => (
                live.inputs(),
                Acquisition::Inputs {
                    host: live.host().into(),
                    device: live.device().into(),
                    stream: live.stream().clone(),
                },
            ),
        };
        Ok(Self {
            id,
            captured_at: recording.captured_at,
            frames: inputs[0].samples.len(),
            acquisition,
            inputs: inputs
                .iter()
                .map(|input| {
                    Ok(Input {
                        channel: input.channel.clone(),
                        samples: writer.write(&input.samples)?,
                        reached_full_scale: input.reached_full_scale,
                        truncated: input.truncated,
                    })
                })
                .collect::<Result<_>>()?,
        })
    }

    pub fn load(&self, reader: &mut Reader) -> Result<RecordingEntry> {
        self.captured_at.system_time()?;
        let inputs = self
            .inputs
            .iter()
            .map(|input| {
                let samples = reader.read(input.samples)?;
                ensure!(samples.len() == self.frames, "input frame count mismatch");
                Ok(RecordedInput {
                    channel: input.channel.clone(),
                    samples,
                    reached_full_scale: input.reached_full_scale,
                    truncated: input.truncated,
                })
            })
            .collect::<Result<_>>()?;
        let audio = match self.acquisition.clone() {
            Acquisition::Sweep {
                config,
                streams,
                output,
                settings,
                playback,
            } => {
                let sweep = settings.generator(config.rate_hz)?.sweep();
                check_v1_sweep(sweep)?;
                let playback = SweepPlayback {
                    output,
                    sweep,
                    samples: reader.read(playback)?,
                };
                Recording::Sweep(
                    SweepRecording::from_samples(config, *streams, playback, inputs)?.into(),
                )
            }
            Acquisition::Inputs {
                host,
                device,
                stream,
            } => Recording::Inputs(InputRecording::new(host, device, stream, inputs)?.into()),
        };
        Ok(RecordingEntry {
            audio,
            captured_at: self.captured_at,
        })
    }
}
