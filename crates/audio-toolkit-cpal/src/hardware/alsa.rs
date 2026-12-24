//! CPAL 0.18 can choose a non-native PCM byte order without reporting it.
//! Read Linux's metadata for the streams CPAL prepared, before calling play.
use super::{Failure, Route};
use cpal::{SampleFormat, SupportedStreamConfig};
use std::{fs, path::Path};

pub(super) fn verify(route: &Route) -> Result<(), Failure> {
    let owner =
        fs::read_link("/proc/thread-self").map_err(|_| Failure::AlsaConfiguration("duplex"))?;
    let tid = owner
        .file_name()
        .and_then(|s| s.to_str())
        .and_then(|s| s.parse::<u32>().ok())
        .ok_or(Failure::AlsaConfiguration("duplex"))?;
    for (device, direction, suffix, config) in [
        (&route.config.input_device, "input", 'c', &route.input),
        (&route.config.output_device, "output", 'p', &route.output),
    ] {
        if !matches_stream(Path::new("/proc/asound"), device, suffix, tid, config) {
            return Err(Failure::AlsaConfiguration(direction));
        }
    }
    Ok(())
}

fn matches_stream(
    root: &Path,
    id: &str,
    suffix: char,
    tid: u32,
    config: &SupportedStreamConfig,
) -> bool {
    let Ok((card, pcm)) = crate::devices::alsa_pcm(id) else {
        return false;
    };
    let card = if card.bytes().all(|b| b.is_ascii_digit()) {
        format!("card{card}")
    } else if card
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    {
        card.to_owned()
    } else {
        return false;
    };
    let Ok(entries) = fs::read_dir(root.join(card).join(format!("pcm{pcm}{suffix}"))) else {
        return false;
    };
    // A card can have several substreams. Only trust a unique prepared
    // substream owned by the thread that just opened this direction.
    let mut matched = false;
    for entry in entries {
        let Ok(entry) = entry else { return false };
        if !entry.file_name().to_string_lossy().starts_with("sub") {
            continue;
        }
        let Ok(status) = fs::read_to_string(entry.path().join("status")) else {
            return false;
        };
        if field(&status, "owner_pid").and_then(|s| s.parse().ok()) != Some(tid) {
            continue;
        }
        if matched || field(&status, "state") != Some("PREPARED") {
            return false;
        }
        let Ok(params) = fs::read_to_string(entry.path().join("hw_params")) else {
            return false;
        };
        let Some(format) = native_format(config.sample_format()) else {
            return false;
        };
        if field(&params, "format") != Some(format.as_str())
            || field(&params, "channels").and_then(|s| s.parse().ok()) != Some(config.channels())
            || field(&params, "rate").and_then(|s| s.parse().ok()) != Some(config.sample_rate())
        {
            return false;
        }
        matched = true;
    }
    matched
}

fn field<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines()
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.trim() == key)?
        .1
        .split_whitespace()
        .next()
}

fn native_format(format: SampleFormat) -> Option<String> {
    let name = match format {
        SampleFormat::I8 => return Some("S8".into()),
        SampleFormat::U8 => return Some("U8".into()),
        SampleFormat::I16 => "S16",
        SampleFormat::U16 => "U16",
        SampleFormat::I24 => "S24",
        SampleFormat::U24 => "U24",
        SampleFormat::I32 => "S32",
        SampleFormat::U32 => "U32",
        SampleFormat::F32 => "FLOAT",
        SampleFormat::F64 => "FLOAT64",
        _ => return None,
    };
    let order = if cfg!(target_endian = "little") {
        "LE"
    } else {
        "BE"
    };
    Some(format!("{name}_{order}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use cpal::SupportedBufferSize;

    #[test]
    fn only_the_prepared_stream_on_the_opening_thread_at_the_exact_format_and_rate_is_usable() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let path = root.join("card1/pcm2p/sub0");
        fs::create_dir_all(&path).unwrap();
        let config =
            SupportedStreamConfig::new(2, 48_000, SupportedBufferSize::Unknown, SampleFormat::I32);
        let matches = || matches_stream(root, "hw:CARD=1,DEV=2", 'p', 42, &config);
        let params = |format, rate| {
            fs::write(
                path.join("hw_params"),
                format!("format: {format}\nchannels: 2\nrate: {rate} ({rate}/1)\n"),
            )
            .unwrap()
        };
        let (native, swapped) = if cfg!(target_endian = "little") {
            ("S32_LE", "S32_BE")
        } else {
            ("S32_BE", "S32_LE")
        };

        params(native, 48_000);
        fs::write(path.join("status"), "state: PREPARED\nowner_pid   : 42\n").unwrap();
        assert!(matches());
        assert!(!matches_stream(root, "hw:CARD=1,DEV=2", 'c', 42, &config));

        params(swapped, 48_000);
        assert!(!matches());
        params(native, 44_100);
        assert!(!matches());
        params(native, 48_000);
        fs::write(path.join("status"), "state: PREPARED\nowner_pid   : 43\n").unwrap();
        assert!(!matches());

        let other = root.join("card1/pcm2p/sub1");
        fs::create_dir(&other).unwrap();
        fs::write(other.join("status"), "state: PREPARED\nowner_pid   : 42\n").unwrap();
        assert!(!matches());
        fs::copy(path.join("hw_params"), other.join("hw_params")).unwrap();
        assert!(matches());
        fs::copy(other.join("status"), path.join("status")).unwrap();
        assert!(!matches());
    }
}
