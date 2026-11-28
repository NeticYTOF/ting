//! Spectrum regression: bands must actually start at bass frequencies.
//! A pure 55 Hz tone (low A) must light the FIRST band, not band ~15.

#[test]
fn bass_tone_lights_the_first_band() {
    // 2048 stereo frames of a 55 Hz sine at 48 kHz in the ring's layout
    // (interleaved L,R). 55 Hz is firmly bass — with the old Hz-as-bin bug
    // this landed at bin 2-3 (~900 Hz start) and was invisible.
    let m = 2048usize;
    let mut ring = Vec::with_capacity(m * 2);
    for i in 0..m {
        let v = 0.8 * (2.0 * std::f32::consts::PI * 55.0 * i as f32 / 48_000.0).sin();
        ring.push(v);
        ring.push(v);
    }
    let bands = ting::audio::test_spectrum_from_ring(&ring);
    let first = bands[0];
    // Find which band peaks.
    let peak = bands
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.partial_cmp(b.1).unwrap())
        .unwrap()
        .0;
    assert!(
        peak <= 4,
        "a 55 Hz tone must peak in the bass bands (got band {peak}, first={first})"
    );
    assert!(
        first > 0.3,
        "the bass band must actually respond, got {first}"
    );
}

#[test]
fn treble_tone_lights_a_high_band() {
    // 8 kHz sine should land in the upper third, proving the range spans
    // the spectrum rather than piling up near the start.
    let m = 2048usize;
    let mut ring = Vec::with_capacity(m * 2);
    for i in 0..m {
        let v = 0.8 * (2.0 * std::f32::consts::PI * 8_000.0 * i as f32 / 48_000.0).sin();
        ring.push(v);
        ring.push(v);
    }
    let bands = ting::audio::test_spectrum_from_ring(&ring);
    let peak = bands
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.partial_cmp(b.1).unwrap())
        .unwrap()
        .0;
    assert!(
        peak >= 20,
        "an 8 kHz tone must land in the upper bands (got band {peak})"
    );
}
