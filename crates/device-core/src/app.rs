use crate::{
    binding::{Action, Hold, KnobFeel, LayerChange, Page, Profile, ProfileChange, Trigger},
    diagnostics::Sheet,
    hid::{ConsumerReport, Report},
    host::{Dial, DialEvent},
    input::{
        contact::{ContactSample, Expect, Gesture, GestureTiming, Gestures, Panel, Swipe},
        keys::{KeySample, KeyTiming, SideKeys},
        knob::{KnobDecoder, KnobSample, KnobStep, KnobTiming},
    },
    layout::{self, RING_CENTER},
    midi::{Channel, Message, Midi, MidiAction},
    mqtt::EventType,
    pump::ReportPump,
    settings::{Haptics, Home, Percent, Setting, Settings},
    shift::Shift,
    sound::Cue,
    system::{
        BluetoothRow, DeviceRow, Holdings, Radios, ReportHost, SettingsRow, SystemRow, SystemRows,
        ToolRow, ToolRows, WirelessRow, WirelessRows, beside,
    },
    time::Micros,
    tools::{Alarm, Readout, Tool, Tools, WallTime},
};

/// The spacing of two steps in one direction below which an accelerating layer sends more strokes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Acceleration {
    /// Steps closer than this send twice the strokes.
    pub fast_us: u32,
    /// Steps closer than this send four times the strokes.
    pub fastest_us: u32,
}

/// The limits that the decoders and the report pump work with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tuning {
    pub knob: KnobTiming,
    pub gestures: GestureTiming,
    pub panel: Panel,
    pub keys: KeyTiming,
    /// The most equal strokes that wait for the link in a row.
    pub longest_run: u8,
    /// How long a temporary layer stays without input before the home layer returns.
    pub layer_return_us: u32,
    pub acceleration: Acceleration,
}

/// One input to the device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Knob(KnobSample),
    /// One reading of the capacitive controller, with its position on the panel.
    ///
    /// The core turns the position into the upright space of the content by the kept rotation.
    Contact(ContactSample),
    /// The capacitive controller stopped answering, so the contact has no known state.
    ContactLost(Micros),
    Keys(KeySample),
    /// Time passed without another input.
    Tick(Micros),
    /// A host can take reports, and no report of an earlier link is pending.
    LinkUp,
    /// No host can take reports.
    LinkDown,
    /// The link sent the report of the last transition that asked to send one.
    ///
    /// The adapter answers each report once, and it answers none after `LinkDown`.
    Sent,
    /// A host selected the profile that this transition and the later ones take.
    Selected,
    /// A host or the real-time clock gave the seconds since the Unix epoch and the local offset in minutes at an instant.
    Time {
        seconds: u64,
        offset_minutes: i16,
        at: Micros,
    },
    /// A network gave the seconds since the Unix epoch in universal time at an instant, without a local offset.
    NetworkTime {
        seconds: u64,
        at: Micros,
    },
    /// The device moved after a still period.
    Motion(Micros),
    /// A host showed a dial in place of the view of the layer, in place of any dial that it showed before.
    DialOpened(Dial),
    /// A host changed the value of the dial that it shows.
    DialSet(i16),
    /// A host closed the dial that it shows.
    DialClosed,
    /// The program on the host left the serial channel.
    HostLeft,
    /// What the device holds for the rows that wait for it changed.
    Holdings(Holdings),
}

/// What the panel shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    /// One layer of the profile, by its index.
    Layer(u8),
    /// The ring menu of the layers with one entry highlighted.
    Menu { chosen: u8 },
    /// The system list with one row highlighted.
    System { chosen: SystemRow },
    /// The display list with one setting highlighted.
    Display { chosen: Setting },
    /// The values that one setting offers, with one of them highlighted.
    Values { setting: Setting, chosen: u8 },
    /// One page of soft keys with one cell highlighted, from the first key to the sixth cell.
    Keys { page: u8, chosen: u8 },
    /// The tool list with one row highlighted.
    Tools { chosen: ToolRow },
    /// The timers list with one tool highlighted.
    Timers { chosen: Tool },
    /// One tool with what it shows.
    Tool(Readout),
    /// The dial of a host, which shows in place of the view of the layer.
    Dial(Dial),
    /// The battery that the power manager states, which the scene of the runtime carries.
    Battery,
    /// The settings list with one row highlighted.
    Settings { chosen: SettingsRow },
    /// The device list with one row highlighted.
    Device { chosen: DeviceRow },
    /// The diagnostics list with one page highlighted.
    Diagnostics { chosen: Sheet },
    /// One page of answers.
    Sheet(Sheet),
    /// The wireless list with one row highlighted.
    Wireless { chosen: WirelessRow },
    /// The Bluetooth list with one row highlighted.
    Bluetooth { chosen: BluetoothRow },
}

/// How brightly the panel shows the view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Light {
    /// The kept brightness.
    Full,
    /// A quarter of the kept brightness, after the time to dim.
    Dim,
    /// No pixel lit, after the time to turn off.
    Off,
}

impl Light {
    /// The brightness of the panel under the light and the settings, or none when no pixel lights.
    ///
    /// The dim light takes a quarter of the kept brightness and lights at least one percent.
    #[must_use]
    pub fn brightness(self, settings: Settings) -> Option<Percent> {
        let kept = settings.brightness();
        match self {
            Self::Full => Some(kept),
            Self::Dim => Percent::new((kept.value() / 4).max(1)),
            Self::Off => None,
        }
    }
}

/// What the adapters have to do after one transition.
///
/// Each kind arises once at most, so no transition can exceed the record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Effects {
    /// Tick the vibration motor once with this strength.
    pub haptic: Option<Haptics>,
    /// The transition ended in this view and began in another.
    pub view: Option<View>,
    /// Send this report and answer with [`Event::Sent`].
    pub send: Option<Report>,
    /// The transition ended with these settings in effect and began with others.
    pub settings: Option<Settings>,
    /// A key kept these settings, so the store has to hold them.
    pub kept: Option<Settings>,
    /// Ask the host over the host link to run the command of this number.
    pub host: Option<u16>,
    /// Send these MIDI messages, which travel together.
    pub midi: Option<Midi>,
    /// A countdown, a phase, or the alarm ended, so the motor plays its signal.
    pub signal: bool,
    /// The light that the panel takes from this transition.
    pub light: Option<Light>,
    /// The offset that the frame takes from this transition.
    pub shift: Option<Shift>,
    /// The card slot has to answer, because its page opened or a key on the page asked again.
    pub card: bool,
    /// The sound that the speaker owes.
    ///
    /// An end cues its signal whatever the sound setting, and a tick cues the loudness in effect.
    pub cue: Option<Cue>,
    /// The radio has to pair a new host in the place of the chosen one.
    pub pair: bool,
    /// A network gave this wall time, so the real-time clock has to keep it as it keeps a host time.
    pub clock: Option<WallTime>,
    /// Tell the host of its dial about a detent or a press.
    pub dial: Option<DialEvent>,
    /// The `PWR` key closed the dial of the host, so the host has to hear it after any detent or press of the same transition.
    pub dial_closed: bool,
    /// Publish this event type of the dial to Home Assistant through the broker.
    pub assistant: Option<EventType>,
    /// Select another profile slot by this change, as a selection from a host does.
    pub select: Option<ProfileChange>,
}

/// The next state with the effects of one event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Transition {
    pub state: App,
    pub effects: Effects,
}

/// The screen that takes the inputs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Screen {
    /// The view of the active layer.
    Layer,
    /// The ring menu with one layer highlighted.
    Menu { chosen: u8 },
    /// The system list with one row highlighted.
    System { chosen: SystemRow },
    /// The display list with one setting highlighted.
    Display { chosen: Setting },
    /// The values of one setting with one value highlighted.
    ///
    /// A highlight that has moved previews its value.
    Values {
        setting: Setting,
        chosen: u8,
        moved: bool,
    },
    /// One page of soft keys with one cell highlighted.
    Keys { page: u8, chosen: u8 },
    /// The tool list with one row highlighted.
    Tools { chosen: ToolRow },
    /// The timers list with one tool highlighted.
    Timers { chosen: Tool },
    /// The view of one tool.
    Tool(Tool),
    /// The view of the battery.
    Battery,
    /// The settings list with one row highlighted.
    Settings { chosen: SettingsRow },
    /// The device list with one row highlighted.
    Device { chosen: DeviceRow },
    /// The diagnostics list with one page highlighted.
    Diagnostics { chosen: Sheet },
    /// One page of answers.
    Sheet(Sheet),
    /// The wireless list with one row highlighted.
    Wireless { chosen: WirelessRow },
    /// The Bluetooth list with one row highlighted.
    Bluetooth { chosen: BluetoothRow },
}

/// Where a change of screen leads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Destination {
    /// The layer that a change reaches from the active layer.
    Changed(LayerChange),
    /// One layer by its index.
    Layer(u8),
    /// The home layer under the screen of that time.
    Home,
    /// The ring menu with the active layer highlighted.
    Menu,
    /// One screen over the active layer.
    Screen(Screen),
}

/// The sixth cell of a page of soft keys, which holds the change of page.
const MORE: u8 = (layout::GRID_CELLS - 1) as u8;
const SECOND_US: u64 = 1_000_000;

/// The place of the chosen row among the rows of a list, or the first place for a row that the list lacks.
fn place_of<T: PartialEq>(rows: &[T], chosen: &T) -> usize {
    rows.iter().position(|row| row == chosen).unwrap_or(0)
}

/// What an input asks of the adapters beside its view and its report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Asked {
    /// The motor has to tick.
    tick: bool,
    /// A key kept the highlighted value.
    keep: bool,
    /// A key on the card page asked the slot again.
    card: bool,
    /// A key on the pair row asked the radio to pair.
    pair: bool,
}

impl Asked {
    const fn tick(tick: bool) -> Self {
        Self {
            tick,
            keep: false,
            card: false,
            pair: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Link {
    Down,
    Idle,
    /// A report left and its acknowledgement hasn't arrived.
    Busy,
}

/// The device's decisions between its inputs and its adapters.
///
/// One report is in flight at a time, and a lost link forgets the reports that wait.
/// A link that comes up first releases every report identifier, so no press from before the loss stays down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct App {
    tuning: Tuning,
    layer: u8,
    knob: KnobDecoder,
    gestures: Gestures,
    keys: SideKeys,
    pump: ReportPump,
    link: Link,
    /// The active layer binds an action that reaches its target without a host that takes reports.
    layer_works_alone: bool,
    /// What the device holds for the rows that wait for it.
    holdings: Holdings,
    quiet_us: u32,
    previous_at: Option<Micros>,
    /// The forward time since the last step and its direction.
    since_step_us: u32,
    last_step: Option<KnobStep>,
    /// A timestamp moved backward since the last step, so the time since that step is unknown.
    disturbed: bool,
    screen: Screen,
    /// The settings that apply outside a preview.
    kept: Settings,
    /// The host action that the current transition asked for.
    host: Option<u16>,
    /// The event type of the dial that the current transition publishes to Home Assistant.
    assistant: Option<EventType>,
    /// The change of profile slot that the current transition asked for.
    select: Option<ProfileChange>,
    /// The MIDI messages that the current transition asked for.
    midi: Option<Midi>,
    tools: Tools,
    /// A countdown, a phase, or the alarm ended during the current transition.
    signaled: bool,
    light: Light,
    /// The time since the last input or end, which decides the light.
    idle_us: u64,
    /// A finger that woke the dark panel rests, so its samples reach no gesture until it lifts.
    waking: bool,
    /// A motion lit the dark panel, so the next input wakes it alone, until the panel dims again.
    stirred: bool,
    /// The time that passed forward since the start, which names the offset of the frame.
    forward_us: u64,
    /// The radio parts that the board holds, which the system list and the wireless list follow.
    radios: Radios,
    /// The dial that a host shows in place of the view of the layer.
    dial: Option<Dial>,
    /// The detent or the press that the current transition owes the host of the dial.
    dial_event: Option<DialEvent>,
    /// The `PWR` key closed the dial during the current transition.
    dial_closed: bool,
}

impl App {
    /// Starts in the given layer with the given settings and without a link.
    #[must_use]
    pub const fn new(tuning: Tuning, layer: u8, settings: Settings) -> Self {
        Self {
            tuning,
            layer,
            knob: KnobDecoder::new(tuning.knob),
            gestures: Gestures::new(tuning.gestures, tuning.panel),
            keys: SideKeys::new(tuning.keys),
            pump: ReportPump::new(tuning.longest_run),
            link: Link::Down,
            layer_works_alone: false,
            holdings: Holdings {
                gauges: false,
                credentials: false,
            },
            quiet_us: 0,
            previous_at: None,
            since_step_us: u32::MAX,
            last_step: None,
            disturbed: false,
            screen: Screen::Layer,
            kept: settings,
            host: None,
            assistant: None,
            select: None,
            midi: None,
            tools: Tools::new(),
            signaled: false,
            light: Light::Full,
            idle_us: 0,
            waking: false,
            stirred: false,
            forward_us: 0,
            radios: Radios::NONE,
            dial: None,
            dial_event: None,
            dial_closed: false,
        }
    }

    /// The same state on a board that holds these radio parts.
    #[must_use]
    pub const fn with_radios(self, radios: Radios) -> Self {
        Self { radios, ..self }
    }

    /// The radio parts that the board holds, which the system list and the wireless list follow.
    #[must_use]
    pub const fn radios(self) -> Radios {
        self.radios
    }

    /// Takes one event under the given profile.
    #[must_use]
    pub fn transition(mut self, profile: &Profile, event: Event) -> Transition {
        let began_in = self.view();
        let began_with = self.settings();
        let began_on = self.screen;
        let mut asked = Asked::default();
        let showing = self.tools.ended().is_some();
        let (began_light, dark) = (self.light, self.light == Light::Off || self.stirred);
        let began_shift = self.shift();
        if profile.layer(self.layer).is_none() {
            self.go(profile, Destination::Home);
        }
        if let Screen::Menu { chosen } = self.screen
            && profile.layer(chosen).is_none()
        {
            self.screen = Screen::Menu { chosen: self.layer };
        }
        self.repair(profile);
        self.layer_works_alone = Self::works_alone(profile, self.layer);
        let mut clock = None;
        match event {
            Event::Knob(sample) => {
                self.pass(sample.at);
                let (knob, step) = self.knob.sample(sample);
                self.knob = knob;
                if let Some(step) = step
                    && !self.woken(dark)
                    && !self.dismissed(showing)
                {
                    asked = Asked::tick(match self.screen {
                        Screen::Layer => match self.dial {
                            Some(dial) => self.turn_dial(dial, step),
                            None if self.clock_in_place_of_layer() => false,
                            None => self.turn(profile, step),
                        },
                        Screen::Menu { chosen } => {
                            self.browse(profile, chosen, step);
                            true
                        }
                        Screen::System { .. }
                        | Screen::Display { .. }
                        | Screen::Settings { .. }
                        | Screen::Device { .. }
                        | Screen::Wireless { .. }
                        | Screen::Bluetooth { .. }
                        | Screen::Diagnostics { .. }
                        | Screen::Sheet(_)
                        | Screen::Values { .. }
                        | Screen::Tools { .. }
                        | Screen::Timers { .. }
                        | Screen::Tool(_)
                        | Screen::Battery => self.scroll(profile, step == KnobStep::Clockwise),
                        Screen::Keys { .. } => self.walk(profile, step == KnobStep::Clockwise),
                    });
                }
            }
            Event::Contact(sample) => {
                self.pass(sample.at);
                let touching = sample.contact.is_some();
                if touching {
                    self.idle_us = 0;
                }
                if !self.held(dark, touching) {
                    let rotation = self.settings().rotation();
                    let sample = ContactSample {
                        at: sample.at,
                        contact: sample
                            .contact
                            .map(|shown| rotation.to_content(shown, self.tuning.panel)),
                    };
                    let (gestures, gesture) = self.gestures.sample(sample, self.expect(profile));
                    self.gestures = gestures;
                    asked = self.complete(profile, gesture, showing);
                }
            }
            Event::ContactLost(at) => {
                self.pass(at);
                self.gestures = self.gestures.cancel();
                self.waking = false;
            }
            Event::Tick(at) => {
                self.pass(at);
                let (gestures, gesture) = self.gestures.advance(at, self.expect(profile));
                self.gestures = gestures;
                asked = self.complete(profile, gesture, showing);
            }
            Event::Keys(sample) => {
                self.pass(sample.at);
                let (keys, presses) = self.keys.sample(sample);
                self.keys = keys;
                let taken = (presses.boot || presses.power)
                    && (self.woken(dark) || self.dismissed(showing));
                if presses.boot && !taken {
                    asked = self.confirm(profile);
                }
                if presses.power && !taken {
                    self.back(profile);
                }
            }
            Event::LinkUp => {
                if self.link == Link::Down {
                    self.link = Link::Idle;
                    self.pump = self.pump.release_all();
                }
            }
            Event::LinkDown => {
                self.link = Link::Down;
                self.pump = self.pump.reset();
            }
            Event::Sent => {
                if self.link == Link::Busy {
                    self.link = Link::Idle;
                }
            }
            Event::Selected => {
                self.gestures = Gestures::new(self.tuning.gestures, self.tuning.panel);
                self.pump = self.pump.release_all();
                (self.layer, self.screen) = (profile.home(), Screen::Layer);
                self.quiet_us = 0;
            }
            Event::Time {
                seconds,
                offset_minutes,
                at,
            } => {
                self.pass(at);
                self.tools.set_time(seconds, offset_minutes, at);
            }
            Event::NetworkTime { seconds, at } => {
                self.pass(at);
                clock = Some(self.tools.set_universal_time(seconds, at));
            }
            Event::Motion(at) => {
                self.pass(at);
                self.stirred |= self.light == Light::Off;
                self.idle_us = 0;
            }
            Event::DialOpened(dial) => self.place_dial(profile, Some(dial)),
            Event::DialSet(value) => self.dial = self.dial.map(|dial| dial.with_value(value)),
            Event::DialClosed | Event::HostLeft => self.place_dial(profile, None),
            Event::Holdings(holdings) => {
                self.holdings = holdings;
                self.repair(profile);
            }
        }
        if self.gestures.engaged() {
            self.quiet_us = 0;
        }
        if !self.gestures.holds() {
            self.pump = self.pump.let_go();
        }
        let temporary = profile
            .layer(self.layer)
            .is_some_and(|layer| layer.is_temporary());
        // A temporary layer stays under the dial of a host, as it stays under every other screen.
        if temporary
            && self.screen == Screen::Layer
            && self.dial.is_none()
            && self.quiet_us >= self.tuning.layer_return_us
        {
            self.go(profile, Destination::Home);
        }
        let mut send = None;
        if self.link == Link::Idle {
            let (pump, report) = self.pump.next();
            self.pump = pump;
            if report.is_some() {
                self.link = Link::Busy;
            }
            send = report;
        }
        // Steps on the alarm view keep nothing, so leaving the view by any path keeps the set time once.
        asked.keep |= began_on == Screen::Tool(Tool::Alarm) && self.screen != began_on;
        // The card page asks the slot when it opens by any path, so its first frame shows a fresh answer.
        asked.card |= self.screen == Screen::Sheet(Sheet::Card) && began_on != self.screen;
        let settings = self.settings();
        let strength = settings.haptics();
        let host = self.host.take();
        let assistant = self.assistant.take();
        let select = self.select.take();
        let midi = self.midi.take();
        let dial = self.dial_event.take();
        let dial_closed = core::mem::take(&mut self.dial_closed);
        let signal = core::mem::take(&mut self.signaled);
        self.layer_works_alone = Self::works_alone(profile, self.layer);
        self.light = self.lit();
        self.stirred &= self.light == Light::Full;
        Transition {
            state: self,
            effects: Effects {
                haptic: (asked.tick && strength != Haptics::Off).then_some(strength),
                view: (self.view() != began_in).then_some(self.view()),
                send,
                settings: (settings != began_with).then_some(settings),
                kept: asked.keep.then_some(self.kept),
                host,
                midi,
                signal,
                light: (self.light != began_light).then_some(self.light),
                shift: (self.shift() != began_shift).then_some(self.shift()),
                card: asked.card,
                pair: asked.pair,
                clock,
                dial,
                dial_closed,
                assistant,
                select,
                cue: if signal {
                    Some(Cue::Signal)
                } else if asked.tick {
                    settings.sound().loudness().map(Cue::Tick)
                } else {
                    None
                },
            },
        }
    }

    /// Notes an input, and reports whether it woke a dark panel, which takes the input alone.
    const fn woken(&mut self, dark: bool) -> bool {
        self.idle_us = 0;
        self.stirred = false;
        dark
    }

    /// Takes a contact sample, and reports whether a finger that woke the dark panel holds it.
    ///
    /// A contact on a dark panel starts the hold and closes every gesture, and the lift ends the hold.
    fn held(&mut self, dark: bool, touching: bool) -> bool {
        if dark && touching && !self.waking {
            self.waking = true;
            self.stirred = false;
            self.gestures = self.gestures.cancel();
        }
        let held = self.waking;
        if !touching {
            self.waking = false;
        }
        held
    }

    /// The light that the time since the last input or end asks for under the kept settings.
    fn lit(&self) -> Light {
        let dim_us = u64::from(self.kept.dim_after_s()) * SECOND_US;
        let off_us = u64::from(self.kept.sleep_after_s()) * SECOND_US;
        if off_us != 0 && self.idle_us >= off_us {
            Light::Off
        } else if dim_us != 0 && self.idle_us >= dim_us {
            Light::Dim
        } else {
            Light::Full
        }
    }

    /// Takes an input as the end of the showing when an end showed before the input, and reports whether it did.
    ///
    /// The input that ends the showing does nothing else, so an input meant for the end changes no tool and sends nothing.
    const fn dismissed(&mut self, showing: bool) -> bool {
        if showing {
            self.tools.acknowledge();
            self.quiet_us = 0;
        }
        showing
    }

    /// Adds the forward time since the previous timestamp to the quiet period.
    fn pass(&mut self, at: Micros) {
        let previous = self.previous_at.replace(at);
        if previous.is_some_and(|previous| at < previous) {
            self.disturbed = true;
        }
        let elapsed = previous.map_or(0, |previous| at.forward_since(previous));
        self.idle_us = self.idle_us.saturating_add(elapsed);
        self.forward_us = self.forward_us.saturating_add(elapsed);
        let elapsed = u32::try_from(elapsed).unwrap_or(u32::MAX);
        self.quiet_us = self.quiet_us.saturating_add(elapsed);
        self.since_step_us = self.since_step_us.saturating_add(elapsed);
        if self.tools.advance(at, self.kept.alarm()) {
            self.signaled = true;
            self.idle_us = 0;
            // The end lights the panel itself, so the next input ends the showing instead of a wake.
            self.stirred = false;
        }
    }

    /// Changes the screen, and closes the gestures of the earlier screen first.
    ///
    /// A destination that changes nothing closes no gesture.
    /// The destination resolves again after the settle, so a tap that the settle completes keeps its own change of layer.
    fn go(&mut self, profile: &Profile, to: Destination) {
        if self.resolve(profile, to) != (self.layer, self.screen) {
            self.settle(profile);
            self.pump = self.pump.let_go();
            (self.layer, self.screen) = self.resolve(profile, to);
        }
        self.quiet_us = 0;
    }

    fn resolve(&self, profile: &Profile, to: Destination) -> (u8, Screen) {
        match to {
            Destination::Changed(change) => (profile.changed(self.layer, change), Screen::Layer),
            Destination::Layer(layer) => (layer, Screen::Layer),
            Destination::Home => (profile.home(), self.screen),
            Destination::Menu => (self.layer, Screen::Menu { chosen: self.layer }),
            Destination::Screen(screen) => (self.layer, screen),
        }
    }

    /// The gestures that the present screen separates from a plain tap.
    ///
    /// The end of a tool takes a plain tap at once.
    fn expect(&self, profile: &Profile) -> Expect {
        if self.tools.ended().is_some() {
            return Expect {
                double_tap: false,
                long_press: false,
            };
        }
        match self.screen {
            Screen::Layer if self.dial.is_some() => Expect {
                double_tap: false,
                long_press: false,
            },
            Screen::Layer => Expect {
                double_tap: self.binding(profile, Trigger::DoubleTap) != Action::None,
                long_press: true,
            },
            Screen::Menu { .. }
            | Screen::System { .. }
            | Screen::Display { .. }
            | Screen::Settings { .. }
            | Screen::Device { .. }
            | Screen::Wireless { .. }
            | Screen::Bluetooth { .. }
            | Screen::Diagnostics { .. }
            | Screen::Sheet(_)
            | Screen::Values { .. }
            | Screen::Keys { .. }
            | Screen::Tools { .. }
            | Screen::Timers { .. }
            | Screen::Tool(_)
            | Screen::Battery => Expect {
                double_tap: false,
                long_press: false,
            },
        }
    }

    /// Chooses what the present screen highlights, as the `BOOT` key does.
    fn confirm(&mut self, profile: &Profile) -> Asked {
        let mut asked = Asked::default();
        let to = match self.screen {
            Screen::Layer => match self.dial {
                Some(dial) => return self.press_dial(dial),
                None if self.clock_in_place_of_layer() => return asked,
                None => Destination::Menu,
            },
            Screen::Menu { chosen } => Destination::Layer(chosen),
            Screen::System {
                chosen: SystemRow::Keys,
            } => Destination::Screen(Screen::Keys { page: 0, chosen: 0 }),
            Screen::System {
                chosen: SystemRow::Tools,
            } => Destination::Screen(Screen::Tools {
                chosen: ToolRow::Tool(Tool::Clock),
            }),
            Screen::System {
                chosen: SystemRow::Settings,
            } => Destination::Screen(Screen::Settings {
                chosen: SettingsRow::Display,
            }),
            Screen::System {
                chosen: SystemRow::Device,
            } => Destination::Screen(Screen::Device {
                chosen: DeviceRow::Battery,
            }),
            Screen::System {
                chosen: SystemRow::Wireless,
            } => match WirelessRows::of(self.radios, self.holdings)
                .as_slice()
                .first()
            {
                Some(first) => Destination::Screen(Screen::Wireless { chosen: *first }),
                None => return asked,
            },
            Screen::Wireless {
                chosen: WirelessRow::Bluetooth,
            } => Destination::Screen(Screen::Bluetooth {
                chosen: BluetoothRow::Setting(Setting::RadioHost),
            }),
            Screen::Wireless {
                chosen: WirelessRow::Wifi,
            } => Destination::Screen(Screen::Sheet(Sheet::Wifi)),
            Screen::Bluetooth {
                chosen: BluetoothRow::Pair,
            } => {
                asked.pair = true;
                return asked;
            }
            Screen::Settings {
                chosen: SettingsRow::Display,
            } => Destination::Screen(Screen::Display {
                chosen: Setting::Brightness,
            }),
            Screen::Device {
                chosen: DeviceRow::Battery,
            } => Destination::Screen(Screen::Battery),
            Screen::Device {
                chosen: DeviceRow::Diagnostics,
            } => Destination::Screen(Screen::Diagnostics { chosen: Sheet::Bus }),
            Screen::Device {
                chosen: DeviceRow::Audio,
            } => Destination::Screen(Screen::Sheet(Sheet::Audio)),
            Screen::Device {
                chosen: DeviceRow::Microphones,
            } => Destination::Screen(Screen::Sheet(Sheet::Microphones)),
            Screen::Device {
                chosen: DeviceRow::Program,
            } => Destination::Screen(Screen::Sheet(Sheet::Program)),
            Screen::Diagnostics { chosen } => Destination::Screen(Screen::Sheet(chosen)),
            Screen::Sheet(Sheet::Card) => {
                asked.card = true;
                return asked;
            }
            Screen::Sheet(_) => return asked,
            Screen::Battery => return asked,
            Screen::Tools {
                chosen: ToolRow::Tool(tool),
            }
            | Screen::Timers { chosen: tool } => Destination::Screen(Screen::Tool(tool)),
            Screen::Tools {
                chosen: ToolRow::Timers,
            } => Destination::Screen(Screen::Timers {
                chosen: Tool::Countdown,
            }),
            Screen::Tools {
                chosen: ToolRow::Gauges,
            } => Destination::Screen(Screen::Sheet(Sheet::Gauges)),
            Screen::Tool(Tool::Alarm) => {
                let alarm = self.kept.alarm();
                self.kept = self.kept.with_alarm(Alarm {
                    armed: !alarm.armed,
                    ..alarm
                });
                asked.keep = true;
                return asked;
            }
            Screen::Tool(tool) => {
                let at = self.previous_at.unwrap_or(Micros(0));
                self.tools.toggle(tool, at);
                return asked;
            }
            Screen::Keys { page, chosen } => return self.press(profile, page, chosen),
            Screen::Settings {
                chosen: SettingsRow::Setting(setting),
            }
            | Screen::Bluetooth {
                chosen: BluetoothRow::Setting(setting),
            }
            | Screen::Display { chosen: setting } => Destination::Screen(Screen::Values {
                setting,
                chosen: setting.chosen(self.kept),
                moved: false,
            }),
            Screen::Values {
                setting, chosen, ..
            } => {
                self.kept = setting.with(self.kept, chosen);
                asked.keep = true;
                Destination::Screen(Self::list_of(setting))
            }
        };
        self.go(profile, to);
        asked
    }

    /// Leaves the present screen without a choice, as the `PWR` key does.
    ///
    /// The layer view leads to the system list, whose first row the list highlights each time.
    /// The dial of a host closes first, and the host hears of the close.
    fn back(&mut self, profile: &Profile) {
        if self.screen == Screen::Layer && self.dial.is_some() {
            self.dial_closed = true;
            self.place_dial(profile, None);
            return;
        }
        let to = match self.screen {
            Screen::Layer => match SystemRows::of(profile, self.radios, self.report_host())
                .as_slice()
                .first()
            {
                Some(first) => Screen::System { chosen: *first },
                None => Screen::Layer,
            },
            Screen::Menu { .. } | Screen::System { .. } => Screen::Layer,
            Screen::Keys { .. } => Screen::System {
                chosen: SystemRow::Keys,
            },
            Screen::Values { setting, .. } => Self::list_of(setting),
            Screen::Display { .. } => Screen::Settings {
                chosen: SettingsRow::Display,
            },
            Screen::Settings { .. } => Screen::System {
                chosen: SystemRow::Settings,
            },
            Screen::Device { .. } => Screen::System {
                chosen: SystemRow::Device,
            },
            Screen::Wireless { .. } => Screen::System {
                chosen: SystemRow::Wireless,
            },
            Screen::Bluetooth { .. } => Screen::Wireless {
                chosen: WirelessRow::Bluetooth,
            },
            Screen::Tools { .. } => Screen::System {
                chosen: SystemRow::Tools,
            },
            Screen::Timers { .. } => Screen::Tools {
                chosen: ToolRow::Timers,
            },
            Screen::Tool(tool) => Self::list_of_tool(tool),
            Screen::Sheet(Sheet::Gauges) => Screen::Tools {
                chosen: ToolRow::Gauges,
            },
            Screen::Battery => Screen::Device {
                chosen: DeviceRow::Battery,
            },
            Screen::Diagnostics { .. } => Screen::Device {
                chosen: DeviceRow::Diagnostics,
            },
            Screen::Sheet(Sheet::Audio) => Screen::Device {
                chosen: DeviceRow::Audio,
            },
            Screen::Sheet(Sheet::Microphones) => Screen::Device {
                chosen: DeviceRow::Microphones,
            },
            Screen::Sheet(Sheet::Program) => Screen::Device {
                chosen: DeviceRow::Program,
            },
            Screen::Sheet(Sheet::Wifi) => Screen::Wireless {
                chosen: WirelessRow::Wifi,
            },
            Screen::Sheet(page) => Screen::Diagnostics { chosen: page },
        };
        self.go(profile, Destination::Screen(to));
    }

    /// The list that holds a tool, with the tool highlighted: the tool list, or the timers list for a tool that runs and pauses.
    fn list_of_tool(tool: Tool) -> Screen {
        if ToolRow::ALL.contains(&ToolRow::Tool(tool)) {
            Screen::Tools {
                chosen: ToolRow::Tool(tool),
            }
        } else {
            Screen::Timers { chosen: tool }
        }
    }

    /// The list that holds a setting, with the setting highlighted.
    const fn list_of(setting: Setting) -> Screen {
        match setting.home() {
            Home::Display => Screen::Display { chosen: setting },
            Home::Settings => Screen::Settings {
                chosen: SettingsRow::Setting(setting),
            },
            Home::Bluetooth => Screen::Bluetooth {
                chosen: BluetoothRow::Setting(setting),
            },
        }
    }

    /// Moves the highlight of a list by one row and reports whether it moved.
    fn scroll(&mut self, profile: &Profile, forward: bool) -> bool {
        self.quiet_us = 0;
        self.last_step = None;
        let to = match self.screen {
            Screen::System { chosen } => SystemRows::of(profile, self.radios, self.report_host())
                .beside(chosen, forward)
                .map(|chosen| Screen::System { chosen }),
            Screen::Display { chosen } => {
                let place = place_of(&Setting::DISPLAY, &chosen);
                let next = if forward {
                    place.checked_add(1)
                } else {
                    place.checked_sub(1)
                };
                next.and_then(|next| Setting::DISPLAY.get(next))
                    .map(|chosen| Screen::Display { chosen: *chosen })
            }
            Screen::Values {
                setting, chosen, ..
            } => {
                let next = if forward {
                    chosen
                        .checked_add(1)
                        .filter(|next| *next < setting.choices())
                } else {
                    chosen.checked_sub(1)
                };
                next.map(|chosen| Screen::Values {
                    setting,
                    chosen,
                    moved: true,
                })
            }
            Screen::Tools { chosen } => ToolRows::of(self.holdings)
                .beside(chosen, forward)
                .map(|chosen| Screen::Tools { chosen }),
            Screen::Timers { chosen } => {
                beside(&Tool::TIMERS, chosen, forward).map(|chosen| Screen::Timers { chosen })
            }
            Screen::Settings { chosen } => {
                beside(&SettingsRow::ALL, chosen, forward).map(|chosen| Screen::Settings { chosen })
            }
            Screen::Device { chosen } => {
                beside(&DeviceRow::ALL, chosen, forward).map(|chosen| Screen::Device { chosen })
            }
            Screen::Wireless { chosen } => WirelessRows::of(self.radios, self.holdings)
                .beside(chosen, forward)
                .map(|chosen| Screen::Wireless { chosen }),
            Screen::Bluetooth { chosen } => beside(&BluetoothRow::ALL, chosen, forward)
                .map(|chosen| Screen::Bluetooth { chosen }),
            Screen::Diagnostics { chosen } => {
                beside(&Sheet::LISTED, chosen, forward).map(|chosen| Screen::Diagnostics { chosen })
            }
            Screen::Sheet(_) => return false,
            Screen::Tool(Tool::Alarm) => {
                // A step under a resting finger moves by an hour, and the finger completes no gesture after it.
                let held = self.gestures.holds();
                if held {
                    self.gestures = self.gestures.consume();
                }
                let Some(alarm) = self.kept.alarm().stepped(forward, held) else {
                    return false;
                };
                self.kept = self.kept.with_alarm(alarm);
                return true;
            }
            Screen::Tool(tool) => return self.tools.step(tool, forward),
            Screen::Battery => return false,
            Screen::Layer | Screen::Menu { .. } | Screen::Keys { .. } => None,
        };
        let Some(to) = to else {
            return false;
        };
        self.go(profile, Destination::Screen(to));
        true
    }

    /// Moves the highlight of the key grid to the next cell that holds a key, and reports whether it moved.
    fn walk(&mut self, profile: &Profile, forward: bool) -> bool {
        self.quiet_us = 0;
        self.last_step = None;
        let Screen::Keys { page, chosen } = self.screen else {
            return false;
        };
        let Some(held) = profile.page(page) else {
            return false;
        };
        let last_key = held.key_count().saturating_sub(1);
        let more = profile.has_more_pages();
        let next = if !forward && chosen == MORE {
            Some(last_key)
        } else if !forward {
            chosen.checked_sub(1)
        } else if chosen < last_key {
            Some(chosen + 1)
        } else if chosen == last_key && more {
            Some(MORE)
        } else {
            None
        };
        let Some(chosen) = next else {
            return false;
        };
        self.go(profile, Destination::Screen(Screen::Keys { page, chosen }));
        true
    }

    /// Presses one cell of a page of soft keys.
    ///
    /// A key takes the highlight and runs its action, and the sixth cell opens the next page of a profile that holds one.
    fn press(&mut self, profile: &Profile, page: u8, cell: u8) -> Asked {
        self.quiet_us = 0;
        let Some(held) = profile.page(page) else {
            return Asked::default();
        };
        match held.key(cell) {
            Some(key) => {
                let action = key.action();
                self.go(
                    profile,
                    Destination::Screen(Screen::Keys { page, chosen: cell }),
                );
                self.run(profile, action);
                Asked::tick(true)
            }
            // Each page holds a key in its first cell, and the layout and the walk offer the sixth cell with more than one page alone.
            // A cell without a key reaches the press as the change of page.
            None => {
                let next = page.wrapping_add(1) % profile.page_count();
                self.go(
                    profile,
                    Destination::Screen(Screen::Keys {
                        page: next,
                        chosen: 0,
                    }),
                );
                Asked::tick(true)
            }
        }
    }

    /// Replaces a row, a page, or a cell that the profile no longer holds.
    fn repair(&mut self, profile: &Profile) {
        let to = match self.screen {
            Screen::System { chosen } => {
                let rows = SystemRows::of(profile, self.radios, self.report_host());
                match rows.as_slice().first() {
                    Some(first) if rows.position(chosen).is_none() => {
                        Screen::System { chosen: *first }
                    }
                    Some(_) | None => return,
                }
            }
            Screen::Keys { page, chosen } => {
                let more = profile.has_more_pages();
                let holds = |held: &Page| chosen < held.key_count() || (chosen == MORE && more);
                match (
                    profile.page(page),
                    SystemRows::of(profile, self.radios, self.report_host())
                        .as_slice()
                        .first(),
                ) {
                    (Some(held), _) if holds(held) => return,
                    (Some(_), _) => Screen::Keys { page, chosen: 0 },
                    (None, _) if profile.page_count() > 0 => Screen::Keys { page: 0, chosen: 0 },
                    (None, Some(first)) => Screen::System { chosen: *first },
                    (None, None) => Screen::Layer,
                }
            }
            // A row that waits for a holding leaves its list when the holding goes, so the highlight moves to the first row.
            Screen::Tools { chosen } => {
                let rows = ToolRows::of(self.holdings);
                match rows.as_slice().first() {
                    Some(first) if rows.position(chosen).is_none() => {
                        Screen::Tools { chosen: *first }
                    }
                    Some(_) | None => return,
                }
            }
            Screen::Wireless { chosen } => {
                let rows = WirelessRows::of(self.radios, self.holdings);
                match rows.as_slice().first() {
                    Some(_) if rows.position(chosen).is_some() => return,
                    Some(first) => Screen::Wireless { chosen: *first },
                    None => Screen::System {
                        chosen: SystemRow::Wireless,
                    },
                }
            }
            Screen::Layer
            | Screen::Menu { .. }
            | Screen::Display { .. }
            | Screen::Settings { .. }
            | Screen::Device { .. }
            | Screen::Bluetooth { .. }
            | Screen::Diagnostics { .. }
            | Screen::Sheet(_)
            | Screen::Values { .. }
            | Screen::Timers { .. }
            | Screen::Tool(_)
            | Screen::Battery => return,
        };
        self.go(profile, Destination::Screen(to));
    }

    /// Takes a tap on a list of `count` rows around the row at `chosen`.
    fn touch(&mut self, profile: &Profile, gesture: Gesture, count: usize, chosen: usize) -> Asked {
        self.quiet_us = 0;
        let Gesture::Tap(point) = gesture else {
            return Asked::default();
        };
        match layout::hit(&layout::list(count, chosen), point) {
            Some(0) => Asked::tick(self.scroll(profile, false)),
            Some(1) => self.confirm(profile),
            Some(2) => Asked::tick(self.scroll(profile, true)),
            Some(_) | None => Asked::default(),
        }
    }

    fn binding(&self, profile: &Profile, trigger: Trigger) -> Action {
        profile
            .layer(self.layer)
            .map_or(Action::None, |layer| layer.action(trigger))
    }

    /// Runs the binding of one step and reports whether the layer asks for a tick.
    fn turn(&mut self, profile: &Profile, step: KnobStep) -> bool {
        let Some(layer) = profile.layer(self.layer) else {
            return false;
        };
        let feel = layer.feel();
        let clockwise = (step == KnobStep::Clockwise) != feel.inverted();
        let (plain, held) = if clockwise {
            (Trigger::Clockwise, Trigger::HeldClockwise)
        } else {
            (Trigger::Counterclockwise, Trigger::HeldCounterclockwise)
        };
        let mut action = layer.action(plain);
        if self.gestures.holds() {
            self.gestures = self.gestures.consume();
            if layer.action(held) != Action::None {
                action = layer.action(held);
            }
        }
        let limits = self.tuning.acceleration;
        let quick = feel.accelerates() && !self.disturbed && self.last_step == Some(step);
        let factor = if !quick || self.since_step_us >= limits.fast_us {
            1
        } else if self.since_step_us >= limits.fastest_us {
            2
        } else {
            4
        };
        self.since_step_us = 0;
        self.disturbed = false;
        self.last_step = Some(step);
        let most = KnobFeel::MOST_STROKES_PER_STEP
            .min(self.tuning.longest_run)
            .max(1);
        if let Action::Midi(MidiAction::Relative {
            controller,
            encoding,
        }) = action
        {
            // One control change carries the count of the strokes, so a quick step sends no more messages than a slow one.
            let count = i16::from(feel.strokes_per_step().saturating_mul(factor).min(most));
            if let Some(value) = encoding.value(if clockwise { count } else { -count }) {
                self.midi = self.midi.or(Some(Midi::One(Message::ControlChange {
                    channel: layer.channel(),
                    controller,
                    value,
                })));
            }
            self.quiet_us = 0;
            return feel.haptic();
        }
        let repeats = match action {
            Action::Consumer(_) | Action::Keys(_) | Action::Pointer(_) => {
                feel.strokes_per_step().saturating_mul(factor).min(most)
            }
            Action::Macro(_) => feel.strokes_per_step(),
            Action::None
            | Action::Layer(_)
            | Action::Profile(_)
            | Action::Hold(_)
            | Action::Host(_)
            | Action::Assistant(_)
            | Action::Midi(_) => 1,
        };
        for _ in 0..repeats {
            self.run(profile, action);
        }
        self.quiet_us = 0;
        feel.haptic()
    }

    /// Opens, replaces, or closes the dial of a host.
    ///
    /// The dial takes the place of the layer view, so a dial that opens or closes there closes the gestures of the earlier view first.
    /// A tap that waited for a second tap then runs its binding on the layer view, and the quiet period of a temporary layer starts again.
    fn place_dial(&mut self, profile: &Profile, dial: Option<Dial>) {
        if dial.is_some() != self.dial.is_some() {
            if self.screen == Screen::Layer {
                self.settle(profile);
                self.pump = self.pump.let_go();
            }
            self.quiet_us = 0;
        }
        self.dial = dial;
    }

    /// Turns the dial by one detent, owes the host the detent with the value after it, and reports whether the value moved.
    ///
    /// A finger that rests through the step completes no tap when it lifts, as on the layer view.
    fn turn_dial(&mut self, dial: Dial, step: KnobStep) -> bool {
        if self.gestures.holds() {
            self.gestures = self.gestures.consume();
        }
        self.quiet_us = 0;
        self.last_step = None;
        let clockwise = step == KnobStep::Clockwise;
        let (turned, moved) = dial.turned(clockwise);
        self.dial = Some(turned);
        self.dial_event = Some(DialEvent::Turned {
            clockwise,
            value: turned.value(),
        });
        moved
    }

    /// Owes the host a press of the dial at its value, which ticks the motor like the press of a soft key.
    fn press_dial(&mut self, dial: Dial) -> Asked {
        self.quiet_us = 0;
        self.dial_event = Some(DialEvent::Tapped {
            value: dial.value(),
        });
        Asked::tick(true)
    }

    /// Takes a completed gesture on the present screen, or as the end of the showing of an end.
    fn complete(&mut self, profile: &Profile, gesture: Option<Gesture>, showing: bool) -> Asked {
        let Some(gesture) = gesture else {
            return Asked::default();
        };
        if self.dismissed(showing) {
            return Asked::default();
        }
        // A pull from the top opens the system list from the layer view, and it is a swipe down on every other screen.
        let gesture = match (self.screen, gesture) {
            (Screen::Layer, Gesture::PullDown) if self.dial.is_none() => {
                self.quiet_us = 0;
                self.back(profile);
                return Asked::default();
            }
            (_, Gesture::PullDown) => Gesture::Swipe(Swipe::Down),
            (_, gesture) => gesture,
        };
        // A horizontal swipe outside the layer view leaves the screen as the `PWR` key does, like the back gesture of a phone.
        if self.screen != Screen::Layer
            && matches!(gesture, Gesture::Swipe(Swipe::Left | Swipe::Right))
        {
            self.quiet_us = 0;
            self.back(profile);
            return Asked::default();
        }
        match self.screen {
            Screen::Layer => match (self.dial, gesture) {
                (Some(dial), Gesture::Tap(_)) => self.press_dial(dial),
                (Some(_), _) => {
                    self.quiet_us = 0;
                    Asked::default()
                }
                // The clock in place of the layer takes no gesture, because no host takes what the layer would send.
                (None, _) if self.clock_in_place_of_layer() => Asked::default(),
                (None, _) => {
                    self.act(profile, gesture);
                    Asked::default()
                }
            },
            Screen::Menu { chosen } => {
                self.quiet_us = 0;
                if let Gesture::Tap(point) = gesture {
                    let places = layout::ring(usize::from(profile.layer_count()));
                    let entry =
                        layout::hit(&places, point).and_then(|index| u8::try_from(index).ok());
                    if let Some(layer) = entry {
                        self.go(profile, Destination::Layer(layer));
                    } else if RING_CENTER.contains(point) {
                        self.go(profile, Destination::Layer(chosen));
                    }
                }
                Asked::default()
            }
            Screen::System { chosen } => {
                let rows = SystemRows::of(profile, self.radios, self.report_host());
                let row = rows.position(chosen).unwrap_or(0);
                self.touch(profile, gesture, rows.as_slice().len(), row)
            }
            Screen::Display { chosen } => self.touch(
                profile,
                gesture,
                Setting::DISPLAY.len(),
                place_of(&Setting::DISPLAY, &chosen),
            ),
            Screen::Values {
                setting, chosen, ..
            } => self.touch(
                profile,
                gesture,
                usize::from(setting.choices()),
                usize::from(chosen),
            ),
            Screen::Keys { page, .. } => {
                self.quiet_us = 0;
                let Gesture::Tap(point) = gesture else {
                    return Asked::default();
                };
                let keys = profile
                    .page(page)
                    .map_or(0, |held| usize::from(held.key_count()));
                let cells = layout::page(keys, profile.has_more_pages());
                match layout::hit(&cells, point).and_then(|cell| u8::try_from(cell).ok()) {
                    Some(cell) => self.press(profile, page, cell),
                    None => Asked::default(),
                }
            }
            Screen::Tools { chosen } => {
                let rows = ToolRows::of(self.holdings);
                let row = rows.position(chosen).unwrap_or(0);
                self.touch(profile, gesture, rows.as_slice().len(), row)
            }
            Screen::Timers { chosen } => self.touch(
                profile,
                gesture,
                Tool::TIMERS.len(),
                place_of(&Tool::TIMERS, &chosen),
            ),
            Screen::Settings { chosen } => self.touch(
                profile,
                gesture,
                SettingsRow::ALL.len(),
                place_of(&SettingsRow::ALL, &chosen),
            ),
            Screen::Device { chosen } => self.touch(
                profile,
                gesture,
                DeviceRow::ALL.len(),
                place_of(&DeviceRow::ALL, &chosen),
            ),
            Screen::Wireless { chosen } => {
                let rows = WirelessRows::of(self.radios, self.holdings);
                let row = rows.position(chosen).unwrap_or(0);
                self.touch(profile, gesture, rows.as_slice().len(), row)
            }
            Screen::Bluetooth { chosen } => self.touch(
                profile,
                gesture,
                BluetoothRow::ALL.len(),
                place_of(&BluetoothRow::ALL, &chosen),
            ),
            Screen::Diagnostics { chosen } => self.touch(
                profile,
                gesture,
                Sheet::LISTED.len(),
                place_of(&Sheet::LISTED, &chosen),
            ),
            Screen::Tool(_) | Screen::Battery | Screen::Sheet(_) => {
                self.quiet_us = 0;
                Asked::default()
            }
        }
    }

    /// Runs what a gesture on the layer view stands for.
    fn act(&mut self, profile: &Profile, gesture: Gesture) {
        let trigger = match gesture {
            Gesture::LongPress(_) => {
                self.go(profile, Destination::Menu);
                return;
            }
            Gesture::Tap(_) => Trigger::Tap,
            Gesture::DoubleTap(_) => Trigger::DoubleTap,
            Gesture::Swipe(Swipe::Up) => Trigger::SwipeUp,
            Gesture::Swipe(Swipe::Down) | Gesture::PullDown => Trigger::SwipeDown,
            Gesture::Swipe(Swipe::Left) => Trigger::SwipeLeft,
            Gesture::Swipe(Swipe::Right) => Trigger::SwipeRight,
        };
        self.fire(profile, trigger);
    }

    /// Closes the gestures of the present screen before the view changes.
    ///
    /// A tap that waited for a second tap runs its binding on the screen where it began.
    /// A finger that still rests completes nothing on the next screen.
    /// The layer view alone lets a tap wait, so a settled tap asks for no tick and keeps no value.
    fn settle(&mut self, profile: &Profile) {
        let (gestures, gesture) = self.gestures.settle();
        self.gestures = gestures;
        let _layer_tap = self.complete(profile, gesture, false);
    }

    /// Moves the highlight of the ring menu by one entry and wraps at both ends.
    fn browse(&mut self, profile: &Profile, chosen: u8, step: KnobStep) {
        let count = profile.layer_count().max(1);
        let chosen = match step {
            KnobStep::Clockwise => chosen.saturating_add(1) % count,
            KnobStep::Counterclockwise => chosen.checked_sub(1).unwrap_or(count - 1),
        };
        self.go(profile, Destination::Screen(Screen::Menu { chosen }));
        self.last_step = None;
    }

    fn fire(&mut self, profile: &Profile, trigger: Trigger) {
        let action = self.binding(profile, trigger);
        self.run(profile, action);
        self.quiet_us = 0;
    }

    fn run(&mut self, profile: &Profile, action: Action) {
        match action {
            Action::None => {}
            Action::Consumer(usage) => {
                self.stroke(Report::Consumer(ConsumerReport::pressed(usage)))
            }
            Action::Keys(report) => self.stroke(Report::Keyboard(report)),
            Action::Pointer(report) => self.stroke(Report::Pointer(report)),
            Action::Macro(index) => {
                if let Some(steps) = profile.macro_at(index) {
                    for press in steps.presses() {
                        self.stroke(press);
                    }
                }
            }
            Action::Layer(change) => self.go(profile, Destination::Changed(change)),
            Action::Hold(hold) => self.hold(hold),
            Action::Host(id) => self.host = Some(id),
            Action::Assistant(event) => self.assistant = Some(event),
            Action::Profile(change) => self.select = Some(change),
            Action::Midi(action) => {
                let channel = profile
                    .layer(self.layer)
                    .map_or(Channel::FIRST, |layer| layer.channel());
                let midi = match action {
                    // The profile admits a relative control change on knob steps alone, which `turn` sends with their count.
                    MidiAction::Relative { .. } => None,
                    MidiAction::Control { controller, value } => {
                        Some(Midi::One(Message::ControlChange {
                            channel,
                            controller,
                            value,
                        }))
                    }
                    MidiAction::Note { note, velocity } => Some(Midi::Pair(
                        Message::NoteOn {
                            channel,
                            note,
                            velocity,
                        },
                        Message::NoteOff { channel, note },
                    )),
                    MidiAction::Program(program) => {
                        Some(Midi::One(Message::ProgramChange { channel, program }))
                    }
                };
                self.midi = self.midi.or(midi);
            }
        }
    }

    /// Whether a host takes the reports of the device.
    fn report_host(&self) -> ReportHost {
        if self.link == Link::Down {
            ReportHost::Absent
        } else {
            ReportHost::Present
        }
    }

    /// Whether a layer of the profile binds an action that reaches its target without a host that takes reports.
    fn works_alone(profile: &Profile, layer: u8) -> bool {
        profile
            .layer(layer)
            .is_some_and(|layer| layer.works_without_report_host())
    }

    /// Whether the layer view shows the clock in place of its layer.
    ///
    /// No host takes the reports of the layer, no host dial shows, and the layer binds nothing that works without a host.
    fn clock_in_place_of_layer(&self) -> bool {
        self.screen == Screen::Layer
            && self.dial.is_none()
            && self.link == Link::Down
            && !self.layer_works_alone
    }

    /// Strokes the opening key of a hold, or its moving key once the pump holds its modifiers.
    ///
    /// The pump keeps the hold, so a stroke that found no room leaves the next step to open again.
    fn hold(&mut self, hold: Hold) {
        if self.link == Link::Down || !self.gestures.holds() {
            return;
        }
        let key = if self.pump.held() == hold.modifiers() {
            hold.moves()
        } else {
            hold.opens()
        };
        self.pump = self.pump.held_stroke(hold.modifiers(), key).0;
    }

    /// Queues one stroke, or drops it while no host can take reports.
    fn stroke(&mut self, press: Report) {
        if self.link != Link::Down {
            self.pump = self.pump.stroke(press);
        }
    }

    /// What the device holds for the rows that wait for it, as the last holdings event gave it.
    #[must_use]
    pub const fn holdings(self) -> Holdings {
        self.holdings
    }

    /// The index of the active layer.
    #[must_use]
    pub const fn layer(self) -> u8 {
        self.layer
    }

    /// What the panel shows in this state.
    #[must_use]
    pub fn view(self) -> View {
        if let Some(tool) = self.tools.ended() {
            return View::Tool(self.tools.readout(tool, self.kept.alarm()));
        }
        if self.clock_in_place_of_layer() {
            return View::Tool(self.tools.readout(Tool::Clock, self.kept.alarm()));
        }
        match self.screen {
            Screen::Layer => self.dial.map_or(View::Layer(self.layer), View::Dial),
            Screen::Menu { chosen } => View::Menu { chosen },
            Screen::System { chosen } => View::System { chosen },
            Screen::Display { chosen } => View::Display { chosen },
            Screen::Values {
                setting, chosen, ..
            } => View::Values { setting, chosen },
            Screen::Keys { page, chosen } => View::Keys { page, chosen },
            Screen::Tools { chosen } => View::Tools { chosen },
            Screen::Timers { chosen } => View::Timers { chosen },
            Screen::Tool(tool) => View::Tool(self.tools.readout(tool, self.kept.alarm())),
            Screen::Battery => View::Battery,
            Screen::Settings { chosen } => View::Settings { chosen },
            Screen::Device { chosen } => View::Device { chosen },
            Screen::Diagnostics { chosen } => View::Diagnostics { chosen },
            Screen::Sheet(page) => View::Sheet(page),
            Screen::Wireless { chosen } => View::Wireless { chosen },
            Screen::Bluetooth { chosen } => View::Bluetooth { chosen },
        }
    }

    /// The settings in effect, with the value that a highlight previews.
    #[must_use]
    pub fn settings(self) -> Settings {
        match self.screen {
            Screen::Values {
                setting,
                chosen,
                moved: true,
            } if setting.previews() => setting.with(self.kept, chosen),
            Screen::Layer
            | Screen::Menu { .. }
            | Screen::System { .. }
            | Screen::Display { .. }
            | Screen::Settings { .. }
            | Screen::Device { .. }
            | Screen::Wireless { .. }
            | Screen::Bluetooth { .. }
            | Screen::Diagnostics { .. }
            | Screen::Sheet(_)
            | Screen::Values { .. }
            | Screen::Keys { .. }
            | Screen::Tools { .. }
            | Screen::Timers { .. }
            | Screen::Tool(_)
            | Screen::Battery => self.kept,
        }
    }

    /// Whether the microphones page shows on a lit panel, so the input path has to run.
    #[must_use]
    pub fn listening(self) -> bool {
        self.view() == View::Sheet(Sheet::Microphones) && self.light != Light::Off
    }

    /// How brightly the panel shows the view.
    #[must_use]
    pub const fn light(self) -> Light {
        self.light
    }

    /// The offset of the frame after the forward time of the core.
    #[must_use]
    pub fn shift(self) -> Shift {
        Shift::after(self.forward_us)
    }

    #[must_use]
    pub const fn tuning(self) -> Tuning {
        self.tuning
    }

    /// How many strokes the report pump dropped for lack of room.
    #[must_use]
    pub const fn dropped(self) -> u32 {
        self.pump.dropped()
    }
}
