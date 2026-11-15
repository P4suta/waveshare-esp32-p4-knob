use crate::ports::{HidIo, KeysIo, KnobIo, Timebase};

/// The port types of one board.
pub trait Ports {
    type Time: Timebase;
    type Knob: KnobIo;
    type Keys: KeysIo;
    type Hid: HidIo;
}

/// One board behind its ports.
pub struct Board<P: Ports> {
    pub time: P::Time,
    pub knob: P::Knob,
    pub keys: P::Keys,
    pub hid: P::Hid,
}
