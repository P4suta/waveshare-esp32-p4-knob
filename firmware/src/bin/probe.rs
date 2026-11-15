use embassy_time::Timer;
use esp_idf_svc::{
    hal::{
        cpu::Core,
        lcd::{DSI, LcdDriver},
        peripherals::Peripherals,
        task::{block_on, thread::ThreadSpawnConfiguration},
    },
    sys::EspError,
};
use p4knob_firmware::{
    display::link_config,
    ffi::{chip::ChipReport, hid::parsed_reports},
};
use std::{
    sync::mpsc::{RecvTimeoutError, sync_channel},
    thread,
    time::{Duration, Instant},
};

const TIMER_MILLISECONDS: u64 = 100;
const LINK_STACK_BYTES: usize = 8192;
const LINK_WAIT: Duration = Duration::from_millis(300);

/// Starts the display link on the second core and reports whether the driver took the clock source.
///
/// The driver stops the program when it rejects the source.
/// The emulator never reports a locked clock generator, so a call that is still waiting has passed that check.
/// The waiting call yields without sleeping, so it runs on the core that the main task doesn't use.
fn display_clock(link: DSI<'static>) -> Result<(), EspError> {
    let (outcome, observed) = sync_channel(1);
    ThreadSpawnConfiguration {
        pin_to_core: Some(Core::Core1),
        stack_size: LINK_STACK_BYTES,
        ..ThreadSpawnConfiguration::default()
    }
    .set()?;
    let started = thread::Builder::new().spawn(move || {
        let result = LcdDriver::new(link, &link_config()).map(drop);
        if outcome.send(result).is_err() {
            println!("probe display link outcome was dropped");
        }
    });
    ThreadSpawnConfiguration::default().set()?;
    if let Err(error) = started {
        println!("probe display link thread failed: {error}");
        return Ok(());
    }
    match observed.recv_timeout(LINK_WAIT) {
        Ok(Ok(())) | Err(RecvTimeoutError::Timeout) => println!("probe display clock accepted"),
        Ok(Err(error)) => println!("probe display link failed: {error}"),
        Err(RecvTimeoutError::Disconnected) => println!("probe display link thread stopped"),
    }
    Ok(())
}

fn main() {
    esp_idf_svc::sys::link_patches();
    println!("probe started");
    let chip = ChipReport::read();
    println!("probe chip cores={} revision={}", chip.cores, chip.revision);
    let started = Instant::now();
    block_on(Timer::after_millis(TIMER_MILLISECONDS));
    println!(
        "probe timer requested_ms={TIMER_MILLISECONDS} elapsed_ms={}",
        started.elapsed().as_millis()
    );
    if let Err(error) = Peripherals::take().and_then(|peripherals| display_clock(peripherals.dsi)) {
        println!("probe display link setup failed: {error}");
    }
    match parsed_reports() {
        Some(reports) => {
            for report in reports {
                println!(
                    "probe report id={} type={} protocol={} bytes={}",
                    report.identifier, report.kind, report.protocol, report.bytes
                );
            }
        }
        None => println!("probe report map rejected"),
    }
    println!("probe finished");
}
