use device_core::registry::DESK;
use device_runtime::run;
use device_ui::canvas::PIXELS;
use esp_idf_svc::{
    hal::{peripherals::Peripherals, task::block_on},
    sys::EspError,
};
use p4knob_firmware::{
    board::{self, Started},
    panel::Panel,
    sampler::Sampler,
    time,
};
use std::{convert::Infallible, thread, time::Duration};

/// The status statements that follow the start, which the emulator probe reads.
const STATUSES: u32 = 3;
/// The time between two status statements, which holds more than one pause of a task that starts again.
const STATUS_PERIOD: Duration = Duration::from_millis(1500);
const STATUS_STACK_BYTES: usize = 4096;

/// Prints how often the sampler read and how often the display task began a start.
///
/// Both counts grow while the timer callback and the tasks run.
fn report_status() {
    let printed = thread::Builder::new()
        .stack_size(STATUS_STACK_BYTES)
        .spawn(|| {
            for _ in 0..STATUSES {
                thread::sleep(STATUS_PERIOD);
                println!(
                    "knob status reads={} waits={} panel_resets={} lost={}",
                    Sampler::reads(),
                    time::waits(),
                    Panel::resets(),
                    Sampler::lost()
                );
            }
        });
    if let Err(error) = printed {
        println!("knob status thread failed: {error}");
    }
}

/// Starts the board and runs the device tasks on this thread.
fn start(frame: &mut [u8; PIXELS]) -> Result<Infallible, EspError> {
    let Started {
        board,
        resting: _resting,
        sampler: _sampler,
        boot_key_high,
        power_key_high,
        usb_started,
        guard_started,
        store_opened,
    } = board::start(Peripherals::take()?)?;
    println!(
        "knob started boot_key_high={boot_key_high} power_key_high={power_key_high} usb={usb_started} guard={guard_started} store={store_opened}"
    );
    let tasks = run(board, &DESK, frame);
    println!("knob future bytes={}", size_of_val(&tasks));
    report_status();
    match block_on(tasks) {}
}

fn main() {
    esp_idf_svc::sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();
    // The frame of the screens lives on the heap, so the main stack holds the future of the tasks alone.
    let mut pixels = vec![0_u8; PIXELS].into_boxed_slice();
    match <&mut [u8; PIXELS]>::try_from(&mut *pixels) {
        Ok(frame) => match start(frame) {
            Ok(never) => match never {},
            Err(error) => log::error!("knob failed to start: {error}"),
        },
        Err(error) => log::error!("knob frame has another size: {error}"),
    }
}
