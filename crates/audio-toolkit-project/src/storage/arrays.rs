use anyhow::{bail, ensure, Context, Result};
use audio_toolkit_analysis::{ImpulsePoint, TransferEstimate, TransferPoint};
use num_complex::Complex64;
use redb::{ReadOnlyTable, ReadableTable, ReadableTableMetadata, Table, TableDefinition};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub(super) const TABLE: TableDefinition<u64, &[u8]> = TableDefinition::new("arrays");
const CHUNK: usize = 261_888;

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq)]
pub(super) enum Encoding {
    F32,
    Transfer,
    Impulse,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) struct Array {
    id: u32,
    encoding: Encoding,
    count: usize,
    chunk_bytes: usize,
}

impl Array {
    fn key(self, index: u64) -> u64 {
        (u64::from(self.id) << 32) | index
    }

    fn byte_len(self) -> Result<usize> {
        let width = match self.encoding {
            Encoding::F32 => f32::WIDTH,
            Encoding::Transfer => TransferPoint::WIDTH,
            Encoding::Impulse => ImpulsePoint::WIDTH,
        };
        let length = self.count.checked_mul(width).context("array too large")?;
        ensure!(
            length.div_ceil(CHUNK) as u64 <= 1 << 32,
            "array exceeds chunk key space"
        );
        Ok(length)
    }

    pub fn remove(self, table: &mut Table<u64, &[u8]>) -> Result<()> {
        for index in 0..self.byte_len()?.div_ceil(CHUNK) {
            table.remove(self.key(index as u64))?;
        }
        Ok(())
    }
}

pub(super) struct Writer<'a> {
    pub table: Table<'a, u64, &'static [u8]>,
    pub next_id: u32,
}

impl Writer<'_> {
    pub fn write<T: Element>(&mut self, values: &[T]) -> Result<Array> {
        let array = Array {
            id: self.next_id,
            encoding: T::ENCODING,
            count: values.len(),
            chunk_bytes: CHUNK,
        };
        array.byte_len()?;
        self.next_id = self.next_id.checked_add(1).context("too many arrays")?;
        let mut bytes = Vec::with_capacity(CHUNK + T::WIDTH);
        let mut index = 0;
        for value in values {
            value.encode(&mut bytes)?;
            // A transfer point can straddle two chunks.
            if bytes.len() >= CHUNK {
                self.table.insert(array.key(index), &bytes[..CHUNK])?;
                bytes.drain(..CHUNK);
                index += 1;
            }
        }
        if !bytes.is_empty() {
            self.table.insert(array.key(index), bytes.as_slice())?;
        }
        Ok(array)
    }
}

pub(super) struct Reader {
    table: ReadOnlyTable<u64, &'static [u8]>,
    ids: HashSet<u32>,
    remaining: u64,
    pub next_id: u32,
}

impl Reader {
    pub fn new(table: ReadOnlyTable<u64, &'static [u8]>) -> Result<Self> {
        Ok(Self {
            remaining: table.len()?,
            table,
            ids: HashSet::new(),
            next_id: 0,
        })
    }

    pub fn finish(self) -> Result<()> {
        ensure!(self.remaining == 0, "unexpected array chunks");
        Ok(())
    }

    pub fn read<T: Element>(&mut self, array: Array) -> Result<Vec<T>> {
        ensure!(self.ids.insert(array.id), "duplicate array ID");
        self.next_id = self
            .next_id
            .max(array.id.checked_add(1).context("array ID exhausted")?);
        ensure!(
            array.encoding == T::ENCODING && array.chunk_bytes == CHUNK,
            "invalid array format"
        );
        let length = array.byte_len()?;
        let chunks = length.div_ceil(CHUNK) as u64;
        ensure!(chunks <= self.remaining, "invalid chunk count");
        self.remaining -= chunks;

        // Grow only as verified chunks arrive. Never reserve a manifest-supplied count.
        let mut result = Vec::new();
        let mut buffer = Vec::with_capacity(CHUNK + T::WIDTH);
        for index in 0..chunks {
            let chunk = self.table.get(array.key(index))?.context("missing chunk")?;
            let expected = (length - index as usize * CHUNK).min(CHUNK);
            ensure!(chunk.value().len() == expected, "invalid chunk length");
            buffer.extend_from_slice(chunk.value());
            let mut records = buffer.chunks_exact(T::WIDTH);
            result.try_reserve(records.len())?;
            for record in &mut records {
                result.push(T::decode(record)?);
            }
            let consumed = buffer.len() - records.remainder().len();
            buffer.drain(..consumed);
        }
        Ok(result)
    }
}

pub(super) trait Element: Sized {
    const ENCODING: Encoding;
    const WIDTH: usize;
    fn encode(&self, bytes: &mut Vec<u8>) -> Result<()>;
    fn decode(bytes: &[u8]) -> Result<Self>;
}

impl Element for f32 {
    const ENCODING: Encoding = Encoding::F32;
    const WIDTH: usize = 4;
    fn encode(&self, bytes: &mut Vec<u8>) -> Result<()> {
        bytes.extend(self.to_le_bytes());
        Ok(())
    }
    fn decode(bytes: &[u8]) -> Result<Self> {
        Ok(Self::from_le_bytes(bytes.try_into()?))
    }
}

fn number(bytes: &[u8]) -> Result<f64> {
    finite(f64::from_le_bytes(bytes.try_into()?))
}

fn finite(value: f64) -> Result<f64> {
    ensure!(value.is_finite(), "non-finite result");
    Ok(value)
}

impl Element for ImpulsePoint {
    const ENCODING: Encoding = Encoding::Impulse;
    const WIDTH: usize = 16;
    fn encode(&self, bytes: &mut Vec<u8>) -> Result<()> {
        bytes.extend(finite(self.seconds)?.to_le_bytes());
        bytes.extend(finite(self.relative_amplitude)?.to_le_bytes());
        Ok(())
    }
    fn decode(bytes: &[u8]) -> Result<Self> {
        Ok(Self {
            seconds: number(&bytes[..8])?,
            relative_amplitude: number(&bytes[8..])?,
        })
    }
}

impl Element for TransferPoint {
    const ENCODING: Encoding = Encoding::Transfer;
    const WIDTH: usize = 25;
    fn encode(&self, bytes: &mut Vec<u8>) -> Result<()> {
        let (status, ratio) = match self.estimate {
            TransferEstimate::Measured(r) => (0, r),
            TransferEstimate::WeakExcitation(r) => (1, r),
            TransferEstimate::NoExcitation => (2, Complex64::default()),
        };
        bytes.extend(finite(self.hz)?.to_le_bytes());
        bytes.push(status);
        bytes.extend(finite(ratio.re)?.to_le_bytes());
        bytes.extend(finite(ratio.im)?.to_le_bytes());
        Ok(())
    }
    fn decode(bytes: &[u8]) -> Result<Self> {
        let hz = number(&bytes[..8])?;
        let ratio = Complex64::new(number(&bytes[9..17])?, number(&bytes[17..])?);
        let estimate = match bytes[8] {
            0 => TransferEstimate::Measured(ratio),
            1 => TransferEstimate::WeakExcitation(ratio),
            2 if bytes[9..] == [0; 16] => TransferEstimate::NoExcitation,
            _ => bail!("invalid transfer estimate"),
        };
        Ok(Self { hz, estimate })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_recorded_samples_can_contain_non_finite_values() {
        for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let mut bytes = Vec::new();
            let impulse = ImpulsePoint {
                seconds: 0.,
                relative_amplitude: value,
            };
            let transfer = TransferPoint {
                hz: 100.,
                estimate: TransferEstimate::WeakExcitation(Complex64::new(value, 0.)),
            };
            assert!(impulse.encode(&mut bytes).is_err());
            assert!(transfer.encode(&mut bytes).is_err());

            bytes.clear();
            let sample = value as f32;
            sample.encode(&mut bytes).unwrap();
            assert_eq!(f32::decode(&bytes).unwrap().to_bits(), sample.to_bits());
        }
    }

    #[test]
    fn weak_and_absent_ratios_keep_their_distinct_encodings() {
        let mut bytes = Vec::new();
        for (status, estimate) in [
            (
                1,
                TransferEstimate::WeakExcitation(Complex64::new(-0.0, f64::from_bits(1))),
            ),
            (2, TransferEstimate::NoExcitation),
        ] {
            let point = TransferPoint { hz: 100., estimate };

            bytes.clear();
            point.encode(&mut bytes).unwrap();
            let restored = TransferPoint::decode(&bytes).unwrap();

            assert_eq!(bytes[8], status);
            assert_eq!(restored, point);
            match restored.estimate {
                TransferEstimate::WeakExcitation(ratio) => {
                    assert_eq!(ratio.re.to_bits(), (-0.0f64).to_bits());
                    assert_eq!(ratio.im.to_bits(), 1);
                }
                TransferEstimate::NoExcitation => assert_eq!(&bytes[9..], &[0; 16]),
                TransferEstimate::Measured(_) => unreachable!(),
            }
        }
    }
}
