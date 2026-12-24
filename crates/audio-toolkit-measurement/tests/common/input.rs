use std::{rc::Rc, time::Duration};

use super::common::loopback;
use audio_toolkit_measurement::{
    DuplexBackend, DuplexConfig, DuplexInfo, DuplexStream, FakeBackend, FakeError, FakeStream,
    InputBlock, PrepareError, RequiredChannels,
};

/// Wrap the loopback stream to supply timing, distortion and input errors.
pub struct Input<F> {
    pub fake: FakeBackend,
    pub on_prepare: Box<dyn Fn(&mut DuplexInfo)>,
    pub on_drain: Rc<dyn Fn()>,
    pub on_close: Rc<dyn Fn()>,
    process: F,
}

pub fn input<F: FnMut(&mut InputBlock<'_>, usize) -> Result<usize, FakeError>>(
    process: F,
) -> Input<F> {
    Input {
        fake: loopback(),
        on_prepare: Box::new(|_| {}),
        on_drain: Rc::new(|| {}),
        on_close: Rc::new(|| {}),
        process,
    }
}

pub struct InputStream<F> {
    inner: FakeStream,
    metadata: DuplexInfo,
    on_drain: Rc<dyn Fn()>,
    on_close: Rc<dyn Fn()>,
    process: F,
}

impl<F: FnMut(&mut InputBlock<'_>, usize) -> Result<usize, FakeError> + Clone> DuplexBackend
    for Input<F>
{
    type Error = FakeError;
    type Stream = InputStream<F>;

    fn prepare(
        &mut self,
        config: &DuplexConfig,
        required: RequiredChannels,
    ) -> Result<Self::Stream, PrepareError<Self::Error>> {
        assert_eq!(
            required,
            RequiredChannels {
                highest_input: 1,
                highest_output: 2
            }
        );

        let inner = self.fake.prepare(config, required)?;
        let mut metadata = inner.streams().clone();
        metadata.input.first_sample_time = Some(Duration::from_secs(3));
        metadata.output.first_sample_time = Some(Duration::from_secs(4));
        (self.on_prepare)(&mut metadata);

        Ok(InputStream {
            inner,
            metadata,
            process: self.process.clone(),
            on_drain: self.on_drain.clone(),
            on_close: self.on_close.clone(),
        })
    }
}

impl<F: FnMut(&mut InputBlock<'_>, usize) -> Result<usize, FakeError>> DuplexStream
    for InputStream<F>
{
    type Error = FakeError;

    fn streams(&self) -> &DuplexInfo {
        &self.metadata
    }

    fn exchange(
        &mut self,
        output: &[f32],
        input: &mut InputBlock<'_>,
    ) -> Result<usize, Self::Error> {
        let frames = self.inner.exchange(output, input)?;
        (self.process)(input, frames)
    }

    fn drain_output(&mut self) -> Result<(), Self::Error> {
        (self.on_drain)();
        Ok(())
    }
}

impl<F> Drop for InputStream<F> {
    fn drop(&mut self) {
        (self.on_close)();
    }
}
