use crate::ports::{
    AudioIo, BluetoothIo, BrokerIo, BrokerStore, ByteLink, CaptureIo, CardIo, ClockIo, ConsoleIo,
    ControllerIo, CredentialsStore, HidIo, KeysIo, KnobIo, MidiIo, MotionIo, MotorIo, NetworkTime,
    PanelIo, PlaybackIo, PowerIo, ProfileStore, ProgramIo, SettingsStore, Timebase, UpdateIo,
    UsbWatch, WifiIo,
};

/// The port types of one board.
pub trait Ports {
    type Time: Timebase;
    type Knob: KnobIo;
    type Keys: KeysIo;
    /// The adapter of the shared bus, which holds the reset line of the capacitive controller and the amplifier line.
    type Bus: ControllerIo + ClockIo + PowerIo + MotionIo + PlaybackIo + CaptureIo;
    type Panel: PanelIo;
    type Motor: MotorIo;
    type Audio: AudioIo;
    type Store: SettingsStore;
    type Hid: HidIo;
    type Midi: MidiIo;
    type Usb: UsbWatch;
    type Card: CardIo;
    type Profiles: ProfileStore;
    /// The store of the credentials of one Wi-Fi network, which a host hands over the serial link.
    type Credentials: CredentialsStore;
    /// The store of the broker for Home Assistant, which a host hands over the serial link or the console.
    type Brokers: BrokerStore;
    /// The update slots of the flash, which take a new app image that a host sends over the serial link.
    type Update: UpdateIo;
    type Serial: ByteLink;
    type Program: ProgramIo;
    /// The link of the radio, which carries the reports while no USB host holds the device.
    type Radio: HidIo + BluetoothIo;
    /// The Wi-Fi radio, which joins the network of the kept credentials.
    type Wifi: WifiIo;
    /// The client of the time protocol, which asks the joined network for the time.
    type NetworkTime: NetworkTime;
    /// The text console on the serial side of the plug, which takes credentials and reports the state of the device.
    type Console: ConsoleIo;
    /// The client of the broker for Home Assistant, which reaches the broker over the joined network.
    type Broker: BrokerIo;
}

/// One board behind its ports.
pub struct Board<P: Ports> {
    pub time: P::Time,
    pub knob: P::Knob,
    pub keys: P::Keys,
    pub bus: P::Bus,
    pub panel: P::Panel,
    pub motor: P::Motor,
    pub audio: P::Audio,
    pub store: P::Store,
    pub hid: P::Hid,
    pub midi: P::Midi,
    pub usb: P::Usb,
    pub card: P::Card,
    pub profiles: P::Profiles,
    pub credentials: P::Credentials,
    pub brokers: P::Brokers,
    pub update: P::Update,
    pub serial: P::Serial,
    pub program: P::Program,
    pub radio: P::Radio,
    pub wifi: P::Wifi,
    pub network_time: P::NetworkTime,
    pub console: P::Console,
    pub broker: P::Broker,
}
