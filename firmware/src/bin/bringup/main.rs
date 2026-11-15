mod onboard;
mod services;
mod wireless;

use device_core::hid::{ConsumerReport, ConsumerUsage, Report, ReportId};
use embassy_time::Timer;
use esp_idf_svc::{
    eventloop::EspSystemEventLoop,
    hal::{
        delay::BLOCK,
        gpio::{Input, PinDriver, Pull},
        i2c::{I2cConfig, I2cDriver},
        peripherals::Peripherals,
        reset,
        task::block_on,
        units::Hertz,
    },
    nvs::EspDefaultNvsPartition,
    sys::EspError,
};
use onboard::{AudioParts, CardParts, DisplayParts, Onboard};
use p4knob_firmware::ffi::{chip::ChipReport, usb::UsbDevice};
use services::Services;
use std::{
    io::{Read, Write},
    thread,
    time::{Duration, Instant},
};
use wireless::Wireless;

const HELP: &str = "commands: info, timer, restart, i2c probe, usb status, display probe, card info, audio clock, ota slots, radio init, wifi scan, wifi join SSID<TAB>PASSWORD, sntp sync, mqtt URL, bt scan, ble hid, bt hid";
const TIMER_MILLISECONDS: u64 = 100;
const BUS_HERTZ: u32 = 400_000;
const FIRST_BUS_ADDRESS: u8 = 0x08;
const LAST_BUS_ADDRESS: u8 = 0x77;
const POLL: Duration = Duration::from_millis(20);
const LINE_CAPACITY: usize = 160;
const VOLUME_STEP: [Report; 2] = [
    Report::Consumer(ConsumerReport::pressed(ConsumerUsage::VOLUME_INCREMENT)),
    Report::released(ReportId::Consumer),
];

struct Bench {
    bus: I2cDriver<'static>,
    boot_key: PinDriver<'static, Input>,
    boot_key_closed: bool,
    usb: Option<UsbDevice>,
    onboard: Onboard,
    services: Services,
    wireless: Wireless,
}

impl Bench {
    fn new() -> Result<Self, EspError> {
        let peripherals = Peripherals::take()?;
        let pins = peripherals.pins;
        let bus = I2cDriver::new(
            peripherals.i2c1,
            pins.gpio7,
            pins.gpio8,
            &I2cConfig::new().baudrate(Hertz(BUS_HERTZ)),
        )?;
        let usb = match UsbDevice::start() {
            Ok(usb) => Some(usb),
            Err(error) => {
                println!("usb failed to start: {error}");
                None
            }
        };
        Ok(Self {
            bus,
            boot_key: PinDriver::input(pins.gpio35, Pull::Up)?,
            boot_key_closed: false,
            usb,
            onboard: Onboard::new(
                DisplayParts {
                    regulator: peripherals.ldo3,
                    link: peripherals.dsi,
                    reset: pins.gpio29.into(),
                },
                CardParts {
                    regulator: peripherals.ldo4,
                    slot: peripherals.sdmmc0,
                    clock: pins.gpio43.into(),
                    command: pins.gpio44.into(),
                    data: [
                        pins.gpio39.into(),
                        pins.gpio40.into(),
                        pins.gpio41.into(),
                        pins.gpio42.into(),
                    ],
                },
                AudioParts {
                    port: peripherals.i2s0,
                    bit_clock: pins.gpio12.into(),
                    word_select: pins.gpio10.into(),
                    data_out: pins.gpio9.into(),
                    master_clock: pins.gpio13.into(),
                },
            ),
            services: Services::new(),
            wireless: Wireless::new(
                peripherals.modem,
                EspSystemEventLoop::take()?,
                EspDefaultNvsPartition::take()?,
            ),
        })
    }

    fn info() {
        let report = ChipReport::read();
        println!(
            "chip cores={} revision={} free_heap_bytes={}",
            report.cores, report.revision, report.free_heap_bytes
        );
    }

    fn timer() {
        let started = Instant::now();
        block_on(Timer::after_millis(TIMER_MILLISECONDS));
        println!("timer fired after {} ms", started.elapsed().as_millis());
    }

    fn probe(&mut self) {
        for address in FIRST_BUS_ADDRESS..=LAST_BUS_ADDRESS {
            if self.bus.write(address, &[], BLOCK).is_ok() {
                println!("i2c device at {address:#04x}");
            }
        }
        println!("i2c probe finished");
    }

    fn usb_status(&self) {
        match &self.usb {
            Some(usb) => println!("usb mounted={}", usb.mounted()),
            None => println!("usb unavailable"),
        }
    }

    fn poll_boot_key(&mut self) {
        let closed = self.boot_key.is_low();
        if closed && !self.boot_key_closed {
            let queued = self
                .usb
                .as_ref()
                .is_some_and(|usb| VOLUME_STEP.iter().all(|report| usb.report(*report)));
            println!(
                "boot key closed, usb report queued={queued}, radio report={:?}",
                self.wireless.send(&VOLUME_STEP)
            );
        }
        self.boot_key_closed = closed;
    }

    fn run(&mut self, line: &str) -> Result<(), EspError> {
        match line.trim() {
            "" => Ok(()),
            "info" => {
                Self::info();
                Ok(())
            }
            "timer" => {
                Self::timer();
                Ok(())
            }
            "restart" => reset::restart(),
            "i2c probe" => {
                self.probe();
                Ok(())
            }
            "usb status" => {
                self.usb_status();
                Ok(())
            }
            "display probe" => self.onboard.display(),
            "card info" => self.onboard.card(self.wireless.started()),
            "audio clock" => self.onboard.audio(),
            "ota slots" => Services::slots(),
            "radio init" => self.wireless.radio(),
            "wifi scan" => self.wireless.scan(),
            "sntp sync" => Services::time(),
            "bt scan" => self.wireless.bluetooth_scan(),
            "ble hid" => self.wireless.low_energy_hid(),
            "bt hid" => self.wireless.classic_hid(),
            other => self.run_with_argument(other),
        }
    }

    fn run_with_argument(&mut self, line: &str) -> Result<(), EspError> {
        if let Some((ssid, password)) = line
            .strip_prefix("wifi join ")
            .and_then(|credentials| credentials.split_once('\t'))
        {
            self.wireless.join(ssid, password)
        } else if let Some(url) = line.strip_prefix("mqtt ") {
            self.services.broker(url)
        } else {
            println!("{HELP}");
            Ok(())
        }
    }
}

fn console(bench: &mut Bench) {
    let mut input = std::io::stdin();
    let mut line = String::with_capacity(LINE_CAPACITY);
    let mut byte = [0_u8; 1];
    println!("{HELP}");
    loop {
        bench.poll_boot_key();
        bench.wireless.poll();
        match input.read(&mut byte) {
            Ok(1) if byte[0] == b'\n' || byte[0] == b'\r' => {
                if let Err(error) = bench.run(&line) {
                    println!("error: {error}");
                }
                line.clear();
            }
            Ok(1) if line.len() < LINE_CAPACITY => line.push(char::from(byte[0])),
            Ok(_) | Err(_) => thread::sleep(POLL),
        }
        if std::io::stdout().flush().is_err() {
            thread::sleep(POLL);
        }
    }
}

fn main() {
    esp_idf_svc::sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();
    match Bench::new() {
        Ok(mut bench) => console(&mut bench),
        Err(error) => log::error!("bring-up failed to start: {error}"),
    }
}
