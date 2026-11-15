use crate::ports::{ControllerIo, HidIo, KeysIo, KnobIo, PanelIo, Timebase};

/// The port types of one board.
pub trait Ports {
    type Time: Timebase;
    type Knob: KnobIo;
    type Keys: KeysIo;
    type Controller: ControllerIo;
    type Panel: PanelIo;
    type Hid: HidIo;
}

/// One board behind its ports.
pub struct Board<P: Ports> {
    pub time: P::Time,
    pub knob: P::Knob,
    pub keys: P::Keys,
    pub controller: P::Controller,
    pub panel: P::Panel,
    pub hid: P::Hid,
}
