use crate::ports::{
    ByteLink, CardIo, ClockIo, ControllerIo, HidIo, KeysIo, KnobIo, MidiIo, MotionIo, MotorIo,
    PanelIo, PowerIo, ProfileStore, SettingsStore, Timebase, UsbWatch,
};

/// The port types of one board.
pub trait Ports {
    type Time: Timebase;
    type Knob: KnobIo;
    type Keys: KeysIo;
    /// The adapter of the shared bus, which holds the reset line of the capacitive controller.
    type Bus: ControllerIo + ClockIo + PowerIo + MotionIo;
    type Panel: PanelIo;
    type Motor: MotorIo;
    type Store: SettingsStore;
    type Hid: HidIo;
    type Midi: MidiIo;
    type Usb: UsbWatch;
    type Card: CardIo;
    type Profiles: ProfileStore;
    type Serial: ByteLink;
}

/// One board behind its ports.
pub struct Board<P: Ports> {
    pub time: P::Time,
    pub knob: P::Knob,
    pub keys: P::Keys,
    pub bus: P::Bus,
    pub panel: P::Panel,
    pub motor: P::Motor,
    pub store: P::Store,
    pub hid: P::Hid,
    pub midi: P::Midi,
    pub usb: P::Usb,
    pub card: P::Card,
    pub profiles: P::Profiles,
    pub serial: P::Serial,
}
