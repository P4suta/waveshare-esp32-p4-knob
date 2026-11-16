use device_core::{
    app::{Event, View},
    hid::Report,
    settings::{Haptics, Settings},
};
use embassy_sync::{blocking_mutex::raw::NoopRawMutex, channel::Channel, signal::Signal};

/// The most inputs that wait for the core at once.
pub const EVENTS: usize = 16;

/// One report on its way to the link, with the link state that the core knew when it asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outgoing {
    /// How many link changes the core had taken.
    pub link_changes: u32,
    pub report: Report,
}

/// What the panel has to show, which is one view under the settings in effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scene {
    pub view: View,
    pub settings: Settings,
}

/// What the tasks share.
///
/// One thread runs every task, so the channels need no lock.
pub struct System {
    pub events: Channel<NoopRawMutex, Event, EVENTS>,
    /// The core sends one report at a time, so one slot holds every report that waits.
    pub outbox: Channel<NoopRawMutex, Outgoing, 1>,
    /// The scene that the core entered last, for the display task to show.
    pub scene: Signal<NoopRawMutex, Scene>,
    /// The strength of a haptic tick that the motor task owes.
    pub haptic: Signal<NoopRawMutex, Haptics>,
}

impl System {
    pub const fn new() -> Self {
        Self {
            events: Channel::new(),
            outbox: Channel::new(),
            scene: Signal::new(),
            haptic: Signal::new(),
        }
    }
}
