use device_core::sound::{Cue, Loudness, Tone, Voice};
use p4knob_bsp::{
    audio::{
        MASTER_CLOCK_MULTIPLE, RAMP_SAMPLES, SAMPLE_BITS, SAMPLE_HZ, SIGNAL, SIGNAL_LOUDNESS, TICK,
        peak, sound,
    },
    haptics::{SIGNAL_PULSE, SIGNAL_PULSES, SIGNAL_REST_MS},
    pins::{AUDIO_BIT_CLOCK, AUDIO_DATA_IN, AUDIO_DATA_OUT, AUDIO_MASTER_CLOCK, AUDIO_WORD_SELECT},
    timing::TUNING,
};

/// The peripheral definition of the publisher, which states the format and the wires of the stream.
const PERIPHERALS: &str = include_str!(
    "../../../.agents/skills/waveshare-esp32-p4-knob/references/upstream/boards/boards/esp32_p4_knob_touch_amoled_1_75/board_peripherals.yaml"
);

/// The lines of the stream that the definition names `i2s_audio_out`, whose settings the input stream shares.
fn stream() -> &'static str {
    PERIPHERALS
        .split("- name: i2s_audio_out")
        .nth(1)
        .and_then(|rest| rest.split("- name:").next())
        .unwrap_or_default()
}

/// The number after a key on the first line that starts with the key.
fn number_after(text: &str, key: &str) -> Option<u32> {
    text.lines()
        .find_map(|line| line.trim().strip_prefix(key)?.trim().parse().ok())
}

const LOUDNESSES: [Loudness; 3] = [Loudness::Soft, Loudness::Medium, Loudness::Loud];

#[test]
fn the_stream_takes_the_format_of_the_peripheral_definition() {
    assert!(!stream().is_empty(), "the definition names the stream");
    assert_eq!(number_after(stream(), "sample_rate_hz:"), Some(SAMPLE_HZ));
    assert_eq!(
        number_after(stream(), "data_bit_width:"),
        Some(u32::from(SAMPLE_BITS))
    );
    assert_eq!(
        number_after(stream(), "mclk_multiple:"),
        Some(u32::from(MASTER_CLOCK_MULTIPLE))
    );
    assert!(stream().contains("slot_mode: \"I2S_SLOT_MODE_STEREO\""));
}

#[test]
fn the_stream_wires_are_the_pins_of_the_peripheral_definition() {
    for (key, wire) in [
        ("mclk:", AUDIO_MASTER_CLOCK),
        ("bclk:", AUDIO_BIT_CLOCK),
        ("ws:", AUDIO_WORD_SELECT),
        ("dout:", AUDIO_DATA_OUT),
        ("din:", AUDIO_DATA_IN),
    ] {
        assert_eq!(
            number_after(stream(), key),
            Some(u32::from(wire.pin.number())),
            "{}",
            wire.name
        );
    }
}

#[test]
fn each_louder_value_has_a_higher_peak_and_the_loudest_keeps_half_the_scale_free() {
    let peaks = LOUDNESSES.map(peak);
    assert!(peaks[0] > 0);
    assert!(peaks.windows(2).all(|pair| pair[0] < pair[1]), "{peaks:?}");
    assert!(peaks[2] <= i16::MAX / 2, "{peaks:?}");
}

#[test]
fn the_tick_is_one_tone_that_ends_before_the_next_detent_can_step() {
    let [tone] = TICK;
    assert!(tone.hz > 0);
    let spacing_ms = TUNING.knob.spacing_us / 1_000;
    assert!(u32::from(tone.ms) < spacing_ms, "{} ms", tone.ms);
    assert!(Voice::length(&TICK, SAMPLE_HZ) > 2 * RAMP_SAMPLES);
}

#[test]
fn the_signal_starts_one_tone_with_each_pulse_of_the_motor_signal() {
    let tones: Vec<Tone> = SIGNAL.iter().copied().filter(|tone| tone.hz > 0).collect();
    assert_eq!(tones.len(), usize::from(SIGNAL_PULSES));
    let period_ms = SIGNAL_PULSE.spin_ms + SIGNAL_PULSE.brake_ms + SIGNAL_REST_MS;
    for pair in SIGNAL.chunks(2) {
        let tone = pair[0];
        assert!(tone.hz > 0, "a tone leads each pair");
        assert_eq!(
            tone.ms, SIGNAL_PULSE.spin_ms,
            "a tone lasts as long as a spin"
        );
        if let Some(rest) = pair.get(1) {
            assert_eq!(rest.hz, 0, "a rest follows each tone but the last");
            assert_eq!(tone.ms + rest.ms, period_ms);
        }
    }
    assert_eq!(SIGNAL.last().map(|tone| tone.hz > 0), Some(true));
}

#[test]
fn every_pitch_lies_below_half_the_sample_rate_and_every_tone_holds_both_ramps() {
    for tone in TICK.iter().chain(&SIGNAL).filter(|tone| tone.hz > 0) {
        assert!(u32::from(tone.hz) * 2 < SAMPLE_HZ, "{tone:?}");
        assert!(
            Voice::length(&[*tone], SAMPLE_HZ) > 2 * RAMP_SAMPLES,
            "{tone:?}"
        );
    }
    assert_eq!(RAMP_SAMPLES * 1_000 / SAMPLE_HZ, 1, "a ramp lasts 1 ms");
}

#[test]
fn a_tick_takes_its_loudness_and_the_signal_takes_the_loud_one() {
    for loudness in LOUDNESSES {
        assert_eq!(sound(Cue::Tick(loudness)), (&TICK[..], peak(loudness)));
    }
    assert_eq!(SIGNAL_LOUDNESS, Loudness::Loud);
    assert_eq!(sound(Cue::Signal), (&SIGNAL[..], peak(SIGNAL_LOUDNESS)));
}
