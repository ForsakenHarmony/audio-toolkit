use crate::{InputChannel, RecordedInput};

/// Retain selected channels from complete, interleaved input frames.
/// The caller validates the selection against the device before allocation.
pub(crate) struct InputCollector {
    channels_per_frame: usize,
    inputs: Vec<RecordedInput>,
}

impl InputCollector {
    pub(crate) fn new(selected: Vec<InputChannel>, channels_per_frame: u16, frames: usize) -> Self {
        let inputs = selected
            .into_iter()
            .map(|input| RecordedInput {
                channel: input.channel,
                source: input.source,
                samples: Vec::with_capacity(frames),
                truncated: false,
            })
            .collect();

        Self {
            channels_per_frame: usize::from(channels_per_frame),
            inputs,
        }
    }

    pub(crate) fn append(&mut self, block: &[f32]) {
        let frames = block.chunks_exact(self.channels_per_frame);
        assert!(frames.remainder().is_empty(), "incomplete input frame");

        for input in &mut self.inputs {
            let index = usize::from(input.channel.index);
            input
                .samples
                .extend(frames.clone().map(|frame| frame[index]));
        }
    }

    pub(crate) fn finish(self) -> Vec<RecordedInput> {
        self.inputs
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Channel, InputSource};

    #[test]
    fn collects_external_inputs_in_requested_order_across_blocks() {
        let microphone = InputChannel {
            channel: Channel {
                index: 2,
                description: "Stage mic".into(),
            },
            source: InputSource::Microphone,
        };
        let mixer = InputChannel {
            channel: Channel {
                index: 0,
                description: "Console".into(),
            },
            source: InputSource::MixerFeed,
        };

        let mut collector = InputCollector::new(vec![microphone.clone(), mixer.clone()], 3, 3);

        // A mixer feed, an unused input and a microphone delayed by one frame.
        collector.append(&[0.5, 9.0, 0.0, -0.5, 9.0, 0.25]);
        collector.append(&[0.0, 9.0, -0.25]);

        let inputs = collector.finish();
        let [mic, feed] = inputs.as_slice() else {
            panic!("expected only the two selected inputs")
        };

        assert_eq!(mic.channel, microphone.channel);
        assert_eq!(mic.source, InputSource::Microphone);
        assert_eq!(mic.samples, [0.0, 0.25, -0.25]);

        assert_eq!(feed.channel, mixer.channel);
        assert_eq!(feed.source, InputSource::MixerFeed);
        assert_eq!(feed.samples, [0.5, -0.5, 0.0]);

        assert!(!mic.clipped() && !feed.clipped());
    }
}
