use crate::{Channel, InputBlock, InputLevel, RecordedInput};
use audio_toolkit_units::SamplePeak;

/// Retain selected channels from complete, interleaved input frames.
/// The caller validates the selection against the device before allocation.
pub(crate) struct InputCollector {
    inputs: Vec<RecordedInput>,
    pub(crate) levels: Vec<InputLevel>,
}

impl InputCollector {
    pub(crate) fn new(selected: Vec<Channel>, frames: usize) -> Self {
        let levels = vec![InputLevel::default(); selected.len()];
        let inputs = selected
            .into_iter()
            .map(|channel| RecordedInput {
                channel,
                samples: Vec::with_capacity(frames),
                reached_full_scale: false,
                truncated: false,
            })
            .collect();

        Self { inputs, levels }
    }

    pub(crate) fn append(&mut self, block: &InputBlock<'_>) {
        let frames = block.samples.chunks_exact(block.full_scale.len());
        assert!(frames.remainder().is_empty(), "incomplete input frame");

        for (input, level) in self.inputs.iter_mut().zip(&mut self.levels) {
            let index = usize::from(input.channel.index);
            let start = input.samples.len();
            input
                .samples
                .extend(frames.clone().map(|frame| frame[index]));
            level.peak = SamplePeak::measure(&input.samples[start..]);
            level.full_scale_blocks += usize::from(block.full_scale[index]);
            input.reached_full_scale = level.full_scale_blocks > 0;
        }
    }

    pub(crate) fn finish(self) -> Vec<RecordedInput> {
        self.inputs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collects_external_inputs_in_requested_order_across_blocks() {
        let microphone = Channel {
            index: 2,
            description: "Stage mic".into(),
        };
        let mixer = Channel {
            index: 0,
            description: "Console".into(),
        };

        let mut collector = InputCollector::new(vec![microphone.clone(), mixer.clone()], 3);

        // A mixer feed, an unused input and a microphone delayed by one frame.
        let mut flags = [false; 3];
        let mut samples = [0.0; 6];
        let mut block = InputBlock::new(&mut samples, &mut flags);
        block
            .samples
            .copy_from_slice(&[0.5_f32, 9.0, 0.0, -0.5, 9.0, 0.25]);
        block.check_float_samples();
        collector.append(&block);

        let mut block = InputBlock::new(&mut samples[..3], &mut flags);
        block.samples.copy_from_slice(&[0.0_f32, 9.0, -0.25]);
        block.check_float_samples();
        collector.append(&block);

        let inputs = collector.finish();
        let [mic, feed] = inputs.as_slice() else {
            panic!("expected only the two selected inputs")
        };

        assert_eq!(mic.channel, microphone);
        assert_eq!(mic.samples, [0.0, 0.25, -0.25]);

        assert_eq!(feed.channel, mixer);
        assert_eq!(feed.samples, [0.5, -0.5, 0.0]);

        assert!(!mic.reached_full_scale && !feed.reached_full_scale);
    }
}
