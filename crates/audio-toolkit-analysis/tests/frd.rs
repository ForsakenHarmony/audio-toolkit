use audio_toolkit_analysis::{write_frd, TransferEstimate, TransferPoint};
use rustfft::num_complex::Complex64;

fn measured(hz: f64, re: f64, im: f64) -> TransferPoint {
    TransferPoint {
        hz,
        estimate: TransferEstimate::Measured(Complex64::new(re, im)),
    }
}

#[test]
fn exports_relative_gain_and_signed_phase_on_the_original_grid() {
    let points = [
        measured(20., 0.5, 0.),
        measured(40., 0.5, 0.),
        measured(80., 0.5, 0.),
        measured(160., 0.5, 0.),
        measured(320., 0.5, 0.),
        measured(640., 0.5, 0.),
        measured(1000., 0., -1.),
        measured(1280., 0., -1.),
        measured(2560., 0., -1.),
        measured(5120., 0., -1.),
        measured(10000., 0., 2.),
        measured(15000., 0., 2.),
        measured(20000., 0., 2.),
    ];
    let mut bytes = Vec::new();

    write_frd(&mut bytes, "Woofer", &points).unwrap();

    assert_eq!(bytes, include_bytes!("fixtures/relative.frd"));
}

#[test]
fn skips_unusable_bins_without_filling_gaps_or_inventing_phase() {
    let points = [
        measured(0., 1., 0.),
        measured(20.12345678, 1., 1.),
        TransferPoint {
            hz: 30.,
            estimate: TransferEstimate::WeakExcitation(Complex64::new(1., 0.)),
        },
        TransferPoint {
            hz: 40.,
            estimate: TransferEstimate::NoExcitation,
        },
        measured(50., 0., 0.),
        measured(60., f64::INFINITY, 0.),
        measured(70., 1., f64::NAN),
        measured(f64::NAN, 1., 0.),
        measured(100., -1., 0.),
    ];
    let mut bytes = Vec::new();

    write_frd(&mut bytes, "Sweep 1", &points).unwrap();

    let text = String::from_utf8(bytes).unwrap();
    let rows: Vec<_> = text.lines().filter(|line| !line.starts_with('*')).collect();
    assert_eq!(
        rows,
        [
            "20.123457\t3.010300\t45.000000",
            "100.000000\t0.000000\t180.000000"
        ]
    );
    assert!(text.contains("* Omitted bins: 7"));
}

#[test]
fn rejects_an_empty_response_before_writing_a_header() {
    let mut bytes = Vec::new();

    let result = write_frd(&mut bytes, "Silent", &[measured(100., 0., 0.)]);

    assert_eq!(result.unwrap_err().kind(), std::io::ErrorKind::InvalidData);
    assert!(bytes.is_empty());
}

#[test]
fn keeps_measurement_names_on_one_comment_line() {
    let mut bytes = Vec::new();

    write_frd(&mut bytes, "A\r\n123\t4\t5", &[measured(100., 1., 0.)]).unwrap();

    let text = String::from_utf8(bytes).unwrap();
    assert!(text.starts_with("* Measurement: A  123 4 5\n* Timing reference:"));
}
