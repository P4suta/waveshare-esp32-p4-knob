use crate::{
    binding::{Action, KnobFeel, Profile, Trigger},
    hid::{ConsumerReport, Report},
    input::{
        contact::{ContactSample, Gesture, GestureTiming, Gestures, Panel, Swipe},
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
    /// The highlighted layer of the ring menu while the menu shows.
    menu: Option<u8>,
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
            menu: None,
        }
    }

    /// Takes one event under the given profile.
    #[must_use]
    pub fn transition(mut self, profile: &Profile, event: Event) -> Transition {
        let began_in = self.view();
        let mut haptic = false;
        if profile.layer(self.layer).is_none() {
            self.enter(profile, profile.home());
        }
        if self
            .menu
            .is_some_and(|chosen| profile.layer(chosen).is_none())
        {
            self.menu = Some(self.layer);
        }
        match event {
            Event::Knob(sample) => {
                self.pass(sample.at);
                let (knob, step) = self.knob.sample(sample);
                self.knob = knob;
                if let Some(step) = step {
                    haptic = match self.menu {
                        Some(chosen) => {
                            self.browse(profile, chosen, step);
                            true
                        }
                        None => self.turn(profile, step),
                    };
                }
            }
            Event::Contact(sample) => {
                self.pass(sample.at);
                let awaits_double_tap = self.menu.is_none()
                    && self.binding(profile, Trigger::DoubleTap) != Action::None;
                let (gestures, gesture) = self.gestures.sample(sample, awaits_double_tap);
                self.gestures = gestures;
                self.complete(profile, gesture);
            }
            Event::ContactLost(at) => {
                self.pass(at);
                self.gestures = self.gestures.cancel();
            }
            Event::Tick(at) => {
                self.pass(at);
                let (gestures, gesture) = self.gestures.advance(at);
                self.gestures = gestures;
                self.complete(profile, gesture);
            }
            Event::Keys(sample) => {
                self.pass(sample.at);
                let (keys, presses) = self.keys.sample(sample);
                self.keys = keys;
                if presses.boot {
                    match self.menu {
                        Some(chosen) => self.choose(profile, chosen),
                        None => self.open(profile),
                    }
                }
                if presses.power && self.menu.is_some() {
                    self.settle(profile);
                    self.menu = None;
                    self.quiet_us = 0;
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
        if temporary && self.menu.is_none() && self.quiet_us >= self.tuning.layer_return_us {
            self.enter(profile, profile.home());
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

    /// Enters a layer, and closes the gestures of the present layer first when the layer changes.
    fn enter(&mut self, profile: &Profile, layer: u8) {
        if layer != self.layer {
            self.settle(profile);
        }
        self.quiet_us = 0;
        self.layer = layer;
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
        if let Some(chosen) = self.menu {
            self.quiet_us = 0;
            if let Gesture::Tap(point) = gesture {
                let places = layout::ring(usize::from(profile.layer_count()));
                let entry = layout::hit(&places, point).and_then(|index| u8::try_from(index).ok());
                if let Some(layer) = entry {
                    self.choose(profile, layer);
                } else if RING_CENTER.contains(point) {
                    self.choose(profile, chosen);
                }
            }
            return;
        }
        let trigger = match gesture {
            Gesture::LongPress(_) => {
                self.open(profile);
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

    /// Opens the ring menu with the active layer highlighted.
    fn open(&mut self, profile: &Profile) {
        self.settle(profile);
        self.quiet_us = 0;
        self.menu = Some(self.layer);
    }

    /// Closes the ring menu and enters the layer.
    fn choose(&mut self, profile: &Profile, layer: u8) {
        self.settle(profile);
        self.menu = None;
        self.enter(profile, layer);
    }

    /// Moves the highlight of the ring menu by one entry and wraps at both ends.
    fn browse(&mut self, profile: &Profile, chosen: u8, step: KnobStep) {
        let count = profile.layer_count().max(1);
        self.menu = Some(match step {
            KnobStep::Clockwise => chosen.saturating_add(1) % count,
            KnobStep::Counterclockwise => chosen.checked_sub(1).unwrap_or(count - 1),
        });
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
            Action::Layer(change) => self.enter(profile, profile.changed(self.layer, change)),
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
        match self.menu {
            Some(chosen) => View::Menu { chosen },
            None => View::Layer(self.layer),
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
