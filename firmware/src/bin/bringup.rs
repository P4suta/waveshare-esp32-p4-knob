use embassy_time::Timer;
use esp_idf_svc::{
    bt::{
        Ble, BtDriver,
        ble::gap::{BleGapEvent, EspBleGap, ScanParams},
    },
    eventloop::EspSystemEventLoop,
    hal::{
        delay::BLOCK,
        gpio::{Input, PinDriver, Pull},
        i2c::{I2cConfig, I2cDriver},
        modem::{BluetoothModem, WifiModem},
        peripherals::Peripherals,
        task::block_on,
        units::Hertz,
    },
    nvs::EspDefaultNvsPartition,
    sys::{ESP_ERR_INVALID_ARG, ESP_ERR_INVALID_STATE, EspError},
    wifi::{BlockingWifi, ClientConfiguration, Configuration, EspWifi},
};
use p4knob_firmware::ffi::{
    chip::ChipReport,
    extconn::RadioLink,
    usb::{ConsumerUsage, UsbDevice},
};
use std::{
    io::{Read, Write},
    thread,
    time::{Duration, Instant},
};

const HELP: &str = "commands: info, timer, i2c probe, usb status, radio init, wifi scan, wifi join SSID<TAB>PASSWORD, bt scan";
const TIMER_MILLISECONDS: u64 = 100;
const BUS_HERTZ: u32 = 400_000;
const FIRST_BUS_ADDRESS: u8 = 0x08;
const LAST_BUS_ADDRESS: u8 = 0x77;
const POLL: Duration = Duration::from_millis(20);
const BLUETOOTH_SCAN_SECONDS: u32 = 5;
const LINE_CAPACITY: usize = 160;

struct Bench {
    bus: I2cDriver<'static>,
    boot_key: PinDriver<'static, Input>,
    boot_key_closed: bool,
    usb: Option<UsbDevice>,
    link: Option<RadioLink>,
    wifi_modem: Option<WifiModem<'static>>,
    bluetooth_modem: Option<BluetoothModem<'static>>,
    wifi: Option<BlockingWifi<EspWifi<'static>>>,
    bluetooth: Option<BtDriver<'static, Ble>>,
    events: EspSystemEventLoop,
    storage: EspDefaultNvsPartition,
}

impl Bench {
    fn new() -> Result<Self, EspError> {
        let peripherals = Peripherals::take()?;
        let (wifi_modem, bluetooth_modem) = peripherals.modem.split();
        let bus = I2cDriver::new(
            peripherals.i2c1,
            peripherals.pins.gpio7,
            peripherals.pins.gpio8,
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
            boot_key: PinDriver::input(peripherals.pins.gpio35, Pull::Up)?,
            boot_key_closed: false,
            usb,
            link: None,
            wifi_modem: Some(wifi_modem),
            bluetooth_modem: Some(bluetooth_modem),
            wifi: None,
            bluetooth: None,
            events: EspSystemEventLoop::take()?,
            storage: EspDefaultNvsPartition::take()?,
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
            let queued = self.usb.as_ref().is_some_and(|usb| {
                usb.consumer(ConsumerUsage::VOLUME_INCREMENT)
                    && usb.consumer(ConsumerUsage::RELEASED)
            });
            println!("boot key closed, volume report queued={queued}");
        }
        self.boot_key_closed = closed;
    }

    fn radio(&mut self) -> Result<(), EspError> {
        if self.link.is_none() {
            self.link = Some(RadioLink::start()?);
        }
        println!("radio link started");
        Ok(())
    }

    fn wifi(&mut self) -> Result<&mut BlockingWifi<EspWifi<'static>>, EspError> {
        self.radio()?;
        if let Some(modem) = self.wifi_modem.take() {
            let driver = EspWifi::new(modem, self.events.clone(), Some(self.storage.clone()))?;
            let mut wifi = BlockingWifi::wrap(driver, self.events.clone())?;
            wifi.set_configuration(&Configuration::Client(ClientConfiguration::default()))?;
            wifi.start()?;
            self.wifi = Some(wifi);
        }
        self.wifi
            .as_mut()
            .ok_or_else(EspError::from_infallible::<ESP_ERR_INVALID_STATE>)
    }

    fn scan(&mut self) -> Result<(), EspError> {
        for network in self.wifi()?.scan()? {
            println!(
                "wifi ssid={} channel={} rssi={}",
                network.ssid, network.channel, network.signal_strength
            );
        }
        println!("wifi scan finished");
        Ok(())
    }

    fn join(&mut self, ssid: &str, password: &str) -> Result<(), EspError> {
        let invalid = EspError::from_infallible::<ESP_ERR_INVALID_ARG>;
        let client = ClientConfiguration {
            ssid: ssid.try_into().map_err(|_| invalid())?,
            password: password.try_into().map_err(|_| invalid())?,
            ..ClientConfiguration::default()
        };
        let wifi = self.wifi()?;
        wifi.set_configuration(&Configuration::Client(client))?;
        wifi.connect()?;
        wifi.wait_netif_up()?;
        let address = wifi.wifi().sta_netif().get_ip_info()?;
        println!("wifi joined ip={}", address.ip);
        Ok(())
    }

    fn bluetooth_scan(&mut self) -> Result<(), EspError> {
        self.radio()?;
        if let Some(modem) = self.bluetooth_modem.take() {
            self.bluetooth = Some(BtDriver::new(modem, Some(self.storage.clone()))?);
        }
        let driver = self
            .bluetooth
            .as_ref()
            .ok_or_else(EspError::from_infallible::<ESP_ERR_INVALID_STATE>)?;
        let gap = EspBleGap::new(driver)?;
        gap.subscribe(|event| {
            if let BleGapEvent::ScanResult(result) = event {
                println!("bt {result:?}");
            }
        })?;
        gap.set_scan_params(&ScanParams::default())?;
        gap.start_scanning(BLUETOOTH_SCAN_SECONDS)?;
        thread::sleep(Duration::from_secs(u64::from(BLUETOOTH_SCAN_SECONDS) + 1));
        gap.unsubscribe()?;
        println!("bt scan finished");
        Ok(())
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
            "i2c probe" => {
                self.probe();
                Ok(())
            }
            "usb status" => {
                self.usb_status();
                Ok(())
            }
            "radio init" => self.radio(),
            "wifi scan" => self.scan(),
            "bt scan" => self.bluetooth_scan(),
            other => match other
                .strip_prefix("wifi join ")
                .and_then(|credentials| credentials.split_once('\t'))
            {
                Some((ssid, password)) => self.join(ssid, password),
                None => {
                    println!("{HELP}");
                    Ok(())
                }
            },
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
