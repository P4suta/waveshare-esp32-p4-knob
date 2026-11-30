use core::cell::Cell;
use device_core::{
    app::{Event, Light, View},
    diagnostics::{
        AudioCounters, BusAnswers, CardAnswer, CodecPath, LinkCounters, MicrophoneReading,
        ProgramReading, UsbCounters, WifiReading,
    },
    hid::Report,
    host::{DialEvent, HostGauges},
    link::Transport,
    mqtt::{ClientPhase, EventType},
    power::Battery,
    settings::{Haptics, RadioHost, Settings, Sound},
    shift::Shift,
    sound::Loudness,
    system::Radios,
    time::Micros,
};
use embassy_sync::{blocking_mutex::raw::NoopRawMutex, channel::Channel, signal::Signal};
use pcf85063::Kept;

/// The most inputs that wait for the core at once.
pub const EVENTS: usize = 16;
/// The most asks of the core that wait for the serial task at once.
pub const ASKS: usize = 4;

/// What the core asks of the program on the host, which the serial task passes on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostAsk {
    /// Run the command that the host maps to this number.
    Action(u16),
    /// Hear a detent or a press of the dial of the host.
    Dial(DialEvent),
}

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
    /// The slot of the profile that the view belongs to.
    pub slot: u8,
    /// The output volume of the host in percent, once the host reports one.
    pub volume: Option<u8>,
    /// How brightly the panel shows the view.
    pub light: Light,
    /// The battery that the power manager states last.
    pub battery: Battery,
    /// The offset of the frame on the panel.
    pub shift: Shift,
    /// The answers of the bus chips that the bus task passed last.
    pub bus: BusAnswers,
    /// The counters of the USB port that the core task read last.
    pub usb: UsbCounters,
    /// The answer of the last check of the card slot, or none before the first one.
    pub card: Option<CardAnswer>,
    /// The counters of the host link that the core task read last.
    pub link: LinkCounters,
    /// The output path and the counters of the sounds that the core task read last.
    pub audio: AudioCounters,
    /// The input path and the loudest sample of each microphone that the core task took last.
    pub microphones: MicrophoneReading,
    /// The start of each part and the counters of the program that the core task read last.
    pub program: ProgramReading,
    /// The link to the network and the last synchronization of the clock that the core task read last.
    pub wifi: WifiReading,
    /// Where the client of the broker stands, which the core task read last.
    pub broker: ClientPhase,
    /// The gauges that a host gave, which the core task read last.
    pub gauges: HostGauges,
    /// The radio parts that the board holds, which the system list and the wireless list follow.
    pub radios: Radios,
    /// The link that carries the reports, which the layer view names.
    pub carrier: Option<Transport>,
}

/// What the bus task passes to the core task once in each power period when it changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BusReport {
    pub battery: Battery,
    pub answers: BusAnswers,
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
    /// The battery and the answers of the bus chips that the bus task passed last, for the core task to show.
    pub reports: Signal<NoopRawMutex, BusReport>,
    /// The host time that the bus task owes the real-time clock, with the instant of its arrival.
    pub clock_writes: Signal<NoopRawMutex, (Kept, Micros)>,
    /// The end of a countdown, a phase, or the alarm, whose signal the motor task owes.
    ///
    /// The signal has its own slot, so a tick of the same transition keeps its own.
    pub signal: Signal<NoopRawMutex, ()>,
    /// The end of a countdown or a phase or a firing of `Alarm`, whose tones the audio task owes.
    ///
    /// The tones have their own slot, so a tick of the speaker never takes their place.
    pub sound_signal: Signal<NoopRawMutex, ()>,
    /// The loudness of a tick that the audio task owes.
    pub sound_tick: Signal<NoopRawMutex, Loudness>,
    /// The sound setting after each change, for the audio task to follow.
    pub sounds: Signal<NoopRawMutex, Sound>,
    /// Whether a sound needs the output path of the playback codec, for the bus task to follow.
    ///
    /// The audio task holds one ask open at a time, and the bus task answers each one.
    pub path_asks: Signal<NoopRawMutex, bool>,
    /// What the bus task made of the last ask.
    pub path_answers: Signal<NoopRawMutex, CodecPath>,
    /// Whether the microphones page needs the input path of the input codec, for the bus task to follow.
    ///
    /// The audio task holds one ask open at a time, and the bus task answers each one.
    pub input_asks: Signal<NoopRawMutex, bool>,
    /// What the bus task made of the last ask for the input path.
    pub input_answers: Signal<NoopRawMutex, CodecPath>,
    /// Whether the microphones page shows on a lit panel, which the core task passes to the audio task after each change.
    pub listening: Signal<NoopRawMutex, bool>,
    /// The slot of the profile that the core takes.
    pub active: Cell<u8>,
    /// The link that carries the reports, which the report task sets before it sends the link event of a change.
    pub carrier: Cell<Option<Transport>>,
    /// A filled slot that the host selected, for the core to take.
    pub selections: Signal<NoopRawMutex, u8>,
    /// The output volume that the host reported last, in percent, and zero for a silenced output.
    pub volumes: Signal<NoopRawMutex, u8>,
    /// The host actions and the detents and presses of the dial that the core asked for, which the serial task passes to the host.
    ///
    /// The core drops an ask when the queue is full, so no wait for the host holds the core.
    pub asks: Channel<NoopRawMutex, HostAsk, ASKS>,
    /// The `PWR` key closed the dial of the host, which the serial task sends to the host after the asks that wait.
    ///
    /// The close has a slot of its own, so a full queue of asks never drops it.
    pub dial_closed: Signal<NoopRawMutex, ()>,
    /// The gauges that a host gave and whether that host left, which the serial task keeps and the core task reads once a second.
    pub gauges: Cell<HostGauges>,
    /// The counters of the host link, which the serial task keeps and the core task reads once a second.
    pub link: Cell<LinkCounters>,
    /// The output path and the counters of the sounds, which the audio task keeps and the core task reads once a second.
    pub audio: Cell<AudioCounters>,
    /// The input path and the loudest sample of each microphone since the core task last took them, which the audio task keeps.
    pub microphones: Cell<MicrophoneReading>,
    /// The times that the display task began a start of the panel, which the core task reads once a second.
    pub panel_starts: Cell<u32>,
    /// The radio host that a key kept last, which the core task passes to the link task.
    pub radio_hosts: Signal<NoopRawMutex, RadioHost>,
    /// A key on the pair row asked the radio to pair, which the core task passes to the link task.
    pub pairings: Signal<NoopRawMutex, ()>,
    /// The serial task kept or forgot the credentials, so the network task reads the store again.
    pub credentials: Signal<NoopRawMutex, ()>,
    /// The link to the network and the last synchronization of the clock, which the network task keeps and the core task reads once a second.
    pub wifi: Cell<WifiReading>,
    /// Whether the Wi-Fi link is up, which the network task signals at each change for the broker task.
    pub online: Signal<NoopRawMutex, bool>,
    /// The serial task or the console task kept or forgot the broker, so the broker task reads the store again.
    pub brokers: Signal<NoopRawMutex, ()>,
    /// The event types of the dial that the core published, which the broker task sends to Home Assistant.
    ///
    /// The core drops an event when the queue is full, as it drops an ask of the host.
    pub assistant: Channel<NoopRawMutex, EventType, ASKS>,
    /// Where the client of the broker stands, which the broker task keeps and the core task reads once a second.
    pub broker: Cell<ClientPhase>,
}

impl Default for System {
    fn default() -> Self {
        Self::new()
    }
}

impl System {
    pub const fn new() -> Self {
        Self {
            events: Channel::new(),
            outbox: Channel::new(),
            scene: Signal::new(),
            haptic: Signal::new(),
            signal: Signal::new(),
            sound_signal: Signal::new(),
            sound_tick: Signal::new(),
            sounds: Signal::new(),
            path_asks: Signal::new(),
            path_answers: Signal::new(),
            input_asks: Signal::new(),
            input_answers: Signal::new(),
            listening: Signal::new(),
            clock_writes: Signal::new(),
            reports: Signal::new(),
            active: Cell::new(0),
            carrier: Cell::new(None),
            selections: Signal::new(),
            volumes: Signal::new(),
            asks: Channel::new(),
            dial_closed: Signal::new(),
            gauges: Cell::new(HostGauges::Unset),
            link: Cell::new(LinkCounters::START),
            audio: Cell::new(AudioCounters::START),
            microphones: Cell::new(MicrophoneReading::START),
            panel_starts: Cell::new(0),
            radio_hosts: Signal::new(),
            pairings: Signal::new(),
            credentials: Signal::new(),
            wifi: Cell::new(WifiReading::START),
            online: Signal::new(),
            brokers: Signal::new(),
            assistant: Channel::new(),
            broker: Cell::new(ClientPhase::Unset),
        }
    }
}
