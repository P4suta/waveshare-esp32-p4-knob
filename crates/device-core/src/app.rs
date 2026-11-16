use crate::{
    binding::{Action, KnobFeel, LayerChange, Profile, Trigger},
    hid::{ConsumerReport, Report},
    input::{
        contact::{ContactSample, Expect, Gesture, GestureTiming, Gestures, Panel, Swipe},
        keys::{KeySample, KeyTiming, SideKeys},
        knob::{KnobDecoder, KnobSample, KnobStep, KnobTiming},
    },
    layout::{self, RING_CENTER},
    pump::ReportPump,
    time::Micros,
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
}

/// What the panel shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    /// One layer of the profile, by its index.
    Layer(u8),
    /// The ring menu of the layers with one entry highlighted.
    Menu { chosen: u8 },
}

/// What the adapters have to do after one transition.
///
/// Each kind arises once at most, so no transition can exceed the record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Effects {
    /// Tick the vibration motor once.
    pub haptic: bool,
    /// The transition ended in this view and began in another.
    pub view: Option<View>,
    /// Send this report and answer with [`Event::Sent`].
    pub send: Option<Report>,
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
    /// The view of the active layer.
    Back,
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
    quiet_us: u32,
    previous_at: Option<Micros>,
    /// The forward time since the last step and its direction.
    since_step_us: u32,
    last_step: Option<KnobStep>,
    /// A timestamp moved backward since the last step, so the time since that step is unknown.
    disturbed: bool,
    screen: Screen,
}

impl App {
    /// Starts in the given layer without a link.
    #[must_use]
    pub const fn new(tuning: Tuning, layer: u8) -> Self {
        Self {
            tuning,
            layer,
            knob: KnobDecoder::new(tuning.knob),
            gestures: Gestures::new(tuning.gestures, tuning.panel),
            keys: SideKeys::new(tuning.keys),
            pump: ReportPump::new(tuning.longest_run),
            link: Link::Down,
            quiet_us: 0,
            previous_at: None,
            since_step_us: u32::MAX,
            last_step: None,
            disturbed: false,
            screen: Screen::Layer,
        }
    }

    /// Takes one event under the given profile.
    #[must_use]
    pub fn transition(mut self, profile: &Profile, event: Event) -> Transition {
        let began_in = self.view();
        let mut haptic = false;
        if profile.layer(self.layer).is_none() {
            self.go(profile, Destination::Home);
        }
        if let Screen::Menu { chosen } = self.screen
            && profile.layer(chosen).is_none()
        {
            self.screen = Screen::Menu { chosen: self.layer };
        }
        match event {
            Event::Knob(sample) => {
                self.pass(sample.at);
                let (knob, step) = self.knob.sample(sample);
                self.knob = knob;
                if let Some(step) = step {
                    haptic = match self.screen {
                        Screen::Menu { chosen } => {
                            self.browse(profile, chosen, step);
                            true
                        }
                        Screen::Layer => self.turn(profile, step),
                    };
                }
            }
            Event::Contact(sample) => {
                self.pass(sample.at);
                let (gestures, gesture) = self.gestures.sample(sample, self.expect(profile));
                self.gestures = gestures;
                self.complete(profile, gesture);
            }
            Event::ContactLost(at) => {
                self.pass(at);
                self.gestures = self.gestures.cancel();
            }
            Event::Tick(at) => {
                self.pass(at);
                let (gestures, gesture) = self.gestures.advance(at, self.expect(profile));
                self.gestures = gestures;
                self.complete(profile, gesture);
            }
            Event::Keys(sample) => {
                self.pass(sample.at);
                let (keys, presses) = self.keys.sample(sample);
                self.keys = keys;
                if presses.boot {
                    let to = match self.screen {
                        Screen::Menu { chosen } => Destination::Layer(chosen),
                        Screen::Layer => Destination::Menu,
                    };
                    self.go(profile, to);
                }
                if presses.power && self.screen != Screen::Layer {
                    self.go(profile, Destination::Back);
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
        }
        if self.gestures.engaged() {
            self.quiet_us = 0;
        }
        let temporary = profile
            .layer(self.layer)
            .is_some_and(|layer| layer.is_temporary());
        if temporary && self.screen == Screen::Layer && self.quiet_us >= self.tuning.layer_return_us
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
        Transition {
            state: self,
            effects: Effects {
                haptic,
                view: (self.view() != began_in).then_some(self.view()),
                send,
            },
        }
    }

    /// Adds the forward time since the previous timestamp to the quiet period.
    fn pass(&mut self, at: Micros) {
        let previous = self.previous_at.replace(at);
        if previous.is_some_and(|previous| at < previous) {
            self.disturbed = true;
        }
        let elapsed = previous.map_or(0, |previous| at.forward_since(previous));
        let elapsed = u32::try_from(elapsed).unwrap_or(u32::MAX);
        self.quiet_us = self.quiet_us.saturating_add(elapsed);
        self.since_step_us = self.since_step_us.saturating_add(elapsed);
    }

    /// Changes the screen, and closes the gestures of the earlier screen first.
    ///
    /// A destination that changes nothing closes no gesture.
    /// The destination resolves again after the settle, so a tap that the settle completes keeps its own change of layer.
    fn go(&mut self, profile: &Profile, to: Destination) {
        if self.resolve(profile, to) != (self.layer, self.screen) {
            self.settle(profile);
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
            Destination::Back => (self.layer, Screen::Layer),
        }
    }

    /// The gestures that the present screen separates from a plain tap.
    fn expect(&self, profile: &Profile) -> Expect {
        match self.screen {
            Screen::Layer => Expect {
                double_tap: self.binding(profile, Trigger::DoubleTap) != Action::None,
                long_press: true,
            },
            Screen::Menu { .. } => Expect {
                double_tap: false,
                long_press: false,
            },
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
        if self.gestures.resting() {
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
        let repeats = match action {
            Action::Consumer(_) | Action::Keys(_) | Action::Pointer(_) => {
                feel.strokes_per_step().saturating_mul(factor).min(most)
            }
            Action::Macro(_) => feel.strokes_per_step(),
            Action::None | Action::Layer(_) => 1,
        };
        for _ in 0..repeats {
            self.run(profile, action);
        }
        self.quiet_us = 0;
        feel.haptic()
    }

    fn complete(&mut self, profile: &Profile, gesture: Option<Gesture>) {
        let Some(gesture) = gesture else {
            return;
        };
        if let Screen::Menu { chosen } = self.screen {
            self.quiet_us = 0;
            if let Gesture::Tap(point) = gesture {
                let places = layout::ring(usize::from(profile.layer_count()));
                let entry = layout::hit(&places, point).and_then(|index| u8::try_from(index).ok());
                if let Some(layer) = entry {
                    self.go(profile, Destination::Layer(layer));
                } else if RING_CENTER.contains(point) {
                    self.go(profile, Destination::Layer(chosen));
                }
            }
            return;
        }
        let trigger = match gesture {
            Gesture::LongPress(_) => {
                self.go(profile, Destination::Menu);
                return;
            }
            Gesture::Tap(_) => Trigger::Tap,
            Gesture::DoubleTap(_) => Trigger::DoubleTap,
            Gesture::Swipe(Swipe::Up) => Trigger::SwipeUp,
            Gesture::Swipe(Swipe::Down) => Trigger::SwipeDown,
            Gesture::Swipe(Swipe::Left) => Trigger::SwipeLeft,
            Gesture::Swipe(Swipe::Right) => Trigger::SwipeRight,
        };
        self.fire(profile, trigger);
    }

    /// Closes the gestures of the present screen before the view changes.
    ///
    /// A tap that waited for a second tap runs its binding on the screen where it began.
    /// A finger that still rests completes nothing on the next screen.
    fn settle(&mut self, profile: &Profile) {
        let (gestures, gesture) = self.gestures.settle();
        self.gestures = gestures;
        self.complete(profile, gesture);
    }

    /// Moves the highlight of the ring menu by one entry and wraps at both ends.
    fn browse(&mut self, profile: &Profile, chosen: u8, step: KnobStep) {
        let count = profile.layer_count().max(1);
        let chosen = match step {
            KnobStep::Clockwise => chosen.saturating_add(1) % count,
            KnobStep::Counterclockwise => chosen.checked_sub(1).unwrap_or(count - 1),
        };
        self.screen = Screen::Menu { chosen };
        self.quiet_us = 0;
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
        }
    }

    /// Queues one stroke, or drops it while no host can take reports.
    fn stroke(&mut self, press: Report) {
        if self.link != Link::Down {
            self.pump = self.pump.stroke(press);
        }
    }

    /// The index of the active layer.
    #[must_use]
    pub const fn layer(self) -> u8 {
        self.layer
    }

    /// What the panel shows in this state.
    #[must_use]
    pub const fn view(self) -> View {
        match self.screen {
            Screen::Menu { chosen } => View::Menu { chosen },
            Screen::Layer => View::Layer(self.layer),
        }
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
