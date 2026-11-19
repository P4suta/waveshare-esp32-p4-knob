use device_runtime::ports::AudioIo;
use esp_idf_svc::{
    hal::{
        delay::NON_BLOCK,
        i2s::{
            I2sDriver, I2sTx,
            config::{
                ClockSource, Config, DataBitWidth, MclkMultiple, SlotMode, StdClkConfig, StdConfig,
                StdGpioConfig, StdSlotConfig,
            },
        },
    },
    sys::{CONFIG_ESP32P4_REV_MIN_FULL, EspError},
};
use p4knob_bsp::audio::{
    FRAME_BYTES, MASTER_CLOCK_MULTIPLE, SAMPLE_BITS, SAMPLE_HZ, STREAM_BUFFER_FRAMES,
    STREAM_BUFFERS, STREAM_CHANNELS, frames,
};

/// The bytes of one buffer of the ring, which one call of the stream fills at most.
const BUFFER_BYTES: usize = STREAM_BUFFER_FRAMES as usize * FRAME_BYTES;

// The format names 16 bits, two channels, and a master clock of 256 samples, so the board crate has to state the same.
const _: () = assert!(SAMPLE_BITS == 16);
const _: () = assert!(STREAM_CHANNELS == 2);
const _: () = assert!(MASTER_CLOCK_MULTIPLE == 256);
// The framework leaves a partly filled buffer ahead of its next turn in a ring of more than two buffers.
const _: () = assert!(STREAM_BUFFERS > 2);
// The framework stops the program on the 160 MHz clock in a build for a chip revision before 3.0.
const _: () = assert!(CONFIG_ESP32P4_REV_MIN_FULL >= 300);

/// The format of the stream, which follows the board crate and the publisher's definition of the stream.
///
/// The publisher names the default clock source, which the framework resolves to the 160 MHz clock from chip revision 3.0.
/// The slots take the Philips format of the framework, whose macro for this chip aligns each sample left.
/// The driver clears each buffer after its turn, so a stream without samples plays silence.
#[must_use]
pub fn format() -> StdConfig {
    StdConfig::new(
        Config::default()
            .dma_buffer_count(STREAM_BUFFERS)
            .frames_per_buffer(STREAM_BUFFER_FRAMES)
            .auto_clear(true),
        StdClkConfig::new(SAMPLE_HZ, ClockSource::Pll160M, MclkMultiple::M256),
        StdSlotConfig::philips_slot_default(DataBitWidth::Bits16, SlotMode::Stereo)
            .left_align(true),
        StdGpioConfig::default(),
    )
}

/// The stream of the speaker, whose clocks run from its start until the program ends.
pub struct Stream {
    /// The driver with its output channel running, or nothing after a start that failed.
    driver: Option<I2sDriver<'static, I2sTx>>,
}

impl Stream {
    /// Starts the output channel of a driver, so the clocks of the stream run and the stream plays silence.
    ///
    /// A driver that failed to build or to start leaves a stream that takes no sample, so the program runs without sound.
    #[must_use]
    pub fn start(driver: Result<I2sDriver<'static, I2sTx>, EspError>) -> Self {
        let driver = driver
            .and_then(|mut driver| {
                driver.tx_enable()?;
                Ok(driver)
            })
            .inspect_err(|error| {
                log::warn!("stream failed to start, so the speaker stays silent: {error}")
            })
            .ok();
        Self { driver }
    }

    /// Whether the clocks of the stream run, which each step of the playback codec needs.
    #[must_use]
    pub const fn started(&self) -> bool {
        self.driver.is_some()
    }
}

impl AudioIo for Stream {
    /// Writes the frames of the samples without a wait.
    ///
    /// The driver reports a timeout when no buffer has room, and it reports the bytes of a part that fit.
    fn play(&mut self, samples: &[i16]) -> usize {
        let Some(driver) = self.driver.as_mut() else {
            return 0;
        };
        let mut bytes = [0_u8; BUFFER_BYTES];
        let packed = frames(samples, &mut bytes);
        bytes
            .get(..packed * FRAME_BYTES)
            .and_then(|filled| driver.write(filled, NON_BLOCK).ok())
            .map_or(0, |written| written / FRAME_BYTES)
    }
}
