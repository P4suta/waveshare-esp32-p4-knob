use device_core::diagnostics::CardAnswer;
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
use p4knob_bsp::{
    card::REGULATOR_CHANNEL,
    pins::{CARD_CLOCK, CARD_COMMAND, CARD_DATA},
};
use p4knob_firmware::{
    display::link_config,
    ffi::{
        card::{self, CardWiring},
        chip::ChipReport,
        extconn::RadioLink,
        hid::parsed_reports,
    },
    time,
};
use std::{
    sync::mpsc::{RecvTimeoutError, sync_channel},
    thread,
    time::Duration,
};

const TIMER_MILLISECONDS: u64 = 100;
const LINK_STACK_BYTES: usize = 8192;
const LINK_WAIT: Duration = Duration::from_millis(300);
const RADIO_STACK_BYTES: usize = 8192;
/// How long the probe waits for the start of the coprocessor before it reports a start that still waits.
///
/// Without a coprocessor, the component retries the slave ten times and fails after about 26 seconds on the emulated chip.
const RADIO_WAIT: Duration = Duration::from_secs(40);

/// Starts the coprocessor on a thread of its own and reports what the start did within its wait, under a name of the statement.
///
/// The emulated chip holds no coprocessor, so the outcome shows whether a failed start returns, waits, or stops the program.
fn radio_start(name: &str) {
    let (outcome, observed) = sync_channel(1);
    let started = thread::Builder::new()
        .stack_size(RADIO_STACK_BYTES)
        .spawn(move || {
            let result = RadioLink::start().map(drop);
            if outcome.send(result).is_err() {
                println!("probe radio outcome was dropped");
            }
        });
    if let Err(error) = started {
        println!("probe {name} thread failed: {error}");
        return;
    }
    match observed.recv_timeout(RADIO_WAIT) {
        Ok(Ok(())) => println!("probe {name} started"),
        Ok(Err(error)) => println!("probe {name} failed: {error}"),
        Err(RecvTimeoutError::Timeout) => println!("probe {name} waiting"),
        Err(RecvTimeoutError::Disconnected) => println!("probe {name} thread stopped"),
    }
}

/// Checks the card slot and reports its answer under a name of the statement.
///
/// The emulated chip holds no card, so a check between two starts of the coprocessor shows whether the card slot and the coprocessor share the supply of the card host.
fn card_check(name: &str) {
    let wiring = CardWiring::new(
        CARD_CLOCK.pin.number(),
        CARD_COMMAND.pin.number(),
        CARD_DATA.map(|wire| wire.pin.number()),
        REGULATOR_CHANNEL,
    );
    let answer = match card::check(&wiring) {
        CardAnswer::Ready { .. } => "ready",
        CardAnswer::Unformatted => "unformatted",
        CardAnswer::Silent => "silent",
    };
    println!("probe {name} answered {answer}");
}

/// Starts the display link on the second core and reports whether the driver took the clock source.
///
/// The driver stops the program when it rejects the source.
/// The emulator never reports a locked clock generator, so a call that's still waiting has passed that check.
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
    println!("probe source={}", p4knob_firmware::source());
    let chip = ChipReport::read();
    println!("probe chip cores={} revision={}", chip.cores, chip.revision);
    let started = time::now();
    block_on(Timer::after_millis(TIMER_MILLISECONDS));
    println!(
        "probe timer requested_ms={TIMER_MILLISECONDS} elapsed_ms={}",
        time::since(started).as_millis()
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
    radio_start("radio");
    card_check("card");
    radio_start("radio again");
    card_check("card again");
    println!("probe finished");
}
