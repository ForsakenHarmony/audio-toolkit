use std::io::{self, Write};

use crate::TransferPoint;

/// Write the measured transfer function relative to the generated sweep.
pub fn write_frd(mut output: impl Write, name: &str, points: &[TransferPoint]) -> io::Result<()> {
    let mut rows = points
        .iter()
        .filter_map(|point| {
            let hz = point.hz;
            let db = point.magnitude_db()?;
            let degrees = point.phase_radians()?.to_degrees();
            (hz.is_finite() && hz > 0. && db.is_finite() && degrees.is_finite())
                .then_some((hz, db, degrees))
        })
        .peekable();
    if rows.peek().is_none() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "No frequencies have both a valid gain and phase.",
        ));
    }

    let name = name.replace(char::is_control, " ");
    writeln!(output, "* Measurement: {name}")?;
    writeln!(
        output,
        "* Timing reference: generated sweep. Phase includes uncalibrated path delay."
    )?;
    writeln!(
        output,
        "* Frequency (Hz)\tRelative transfer gain (dB)\tPhase (degrees)"
    )?;

    let mut omitted = points.len();
    for (hz, db, degrees) in rows {
        writeln!(output, "{hz:.6}\t{db:.6}\t{degrees:.6}")?;
        omitted -= 1;
    }
    if omitted != 0 {
        writeln!(output, "* Omitted bins: {omitted}")?;
    }
    Ok(())
}
