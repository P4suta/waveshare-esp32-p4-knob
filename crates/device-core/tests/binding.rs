use device_core::{
    binding::{Action, KnobFeel, Layer, LayerChange, Macro, Name, Profile, ProfileFault, Trigger},
    hid::{
        Axis, ConsumerReport, ConsumerUsage, KeyCode, KeyboardReport, Modifiers, PointerReport,
        Report, ReportId,
    },
    icon::Icon,
};

const VOLUME_UP: Action = Action::Consumer(ConsumerUsage::VOLUME_INCREMENT);
const VOLUME_DOWN: Action = Action::Consumer(ConsumerUsage::VOLUME_DECREMENT);
const MUTE: Action = Action::Consumer(ConsumerUsage::MUTE);

fn name(text: &str) -> Name {
    Name::new(text).unwrap_or_else(|| unreachable!("test names are valid"))
}

#[test]
fn a_layer_shows_the_information_icon_until_it_takes_its_own() {
    let layer = Layer::new(name("Volume"));
    assert_eq!(layer.icon(), Icon::Info);
    let named = layer.with_icon(Icon::VolumeUp);
    assert_eq!(named.icon(), Icon::VolumeUp);
    assert_eq!(named.name(), layer.name());
}

fn layer(text: &str) -> Layer {
    Layer::new(name(text))
}

fn press(usage: ConsumerUsage) -> Report {
    Report::Consumer(ConsumerReport::pressed(usage))
}

fn profile(layers: &[Layer], macros: &[Macro], home: u8) -> Result<Profile, ProfileFault> {
    Profile::new(name("Test"), layers, macros, home)
}

#[test]
fn every_trigger_has_its_own_slot() {
    assert_eq!(
        Trigger::ALL,
        [
            Trigger::Clockwise,
            Trigger::Counterclockwise,
            Trigger::HeldClockwise,
            Trigger::HeldCounterclockwise,
            Trigger::Tap,
            Trigger::DoubleTap,
            Trigger::LongPress,
            Trigger::SwipeUp,
            Trigger::SwipeDown,
            Trigger::SwipeLeft,
            Trigger::SwipeRight,
            Trigger::BootKey,
            Trigger::PowerKey,
        ]
    );
    for (position, trigger) in Trigger::ALL.into_iter().enumerate() {
        assert_eq!(trigger.index(), position, "{trigger:?}");
    }
}

#[test]
fn a_name_holds_one_to_twelve_printable_ascii_characters() {
    for text in ["V", "Volume", "Undo / Redo!", "~ ~"] {
        assert_eq!(Name::new(text).as_ref().map(Name::as_str), Some(text));
    }
    for text in [
        "",
        "Thirteen char",
        "音量",
        "tab\there",
        "bell\u{7}",
        "del\u{7f}",
    ] {
        assert_eq!(Name::new(text), None, "{text:?}");
    }
}

#[test]
fn a_knob_feel_counts_between_one_and_eight_strokes_per_step() {
    assert_eq!(KnobFeel::new(false, 0, true), None);
    assert_eq!(
        KnobFeel::new(false, KnobFeel::MOST_STROKES_PER_STEP + 1, true),
        None
    );
    let feel = KnobFeel::new(true, KnobFeel::MOST_STROKES_PER_STEP, false);
    assert_eq!(feel.map(KnobFeel::inverted), Some(true));
    assert_eq!(feel.map(KnobFeel::strokes_per_step), Some(8));
    assert_eq!(feel.map(KnobFeel::haptic), Some(false));
    assert_eq!(Some(KnobFeel::PLAIN), KnobFeel::new(false, 1, true));
}

#[test]
fn a_new_layer_lasts_binds_nothing_and_feels_plain() {
    let layer = layer("Volume");
    for trigger in Trigger::ALL {
        assert_eq!(layer.action(trigger), Action::None, "{trigger:?}");
    }
    assert_eq!(layer.feel(), KnobFeel::PLAIN);
    assert_eq!(layer.name().as_str(), "Volume");
    assert!(!layer.is_temporary());
    assert!(layer.temporary().is_temporary());
}

#[test]
fn binding_a_trigger_changes_that_trigger_alone() {
    let bound = layer("Volume")
        .bind(Trigger::Clockwise, VOLUME_UP)
        .bind(Trigger::Counterclockwise, VOLUME_DOWN)
        .bind(Trigger::Tap, MUTE)
        .bind(Trigger::Tap, Action::Layer(LayerChange::Next));
    for trigger in Trigger::ALL {
        let expected = match trigger {
            Trigger::Clockwise => VOLUME_UP,
            Trigger::Counterclockwise => VOLUME_DOWN,
            Trigger::Tap => Action::Layer(LayerChange::Next),
            Trigger::HeldClockwise
            | Trigger::HeldCounterclockwise
            | Trigger::DoubleTap
            | Trigger::LongPress
            | Trigger::SwipeUp
            | Trigger::SwipeDown
            | Trigger::SwipeLeft
            | Trigger::SwipeRight
            | Trigger::BootKey
            | Trigger::PowerKey => Action::None,
        };
        assert_eq!(bound.action(trigger), expected, "{trigger:?}");
    }
    let feel = KnobFeel::new(true, 3, false).unwrap_or(KnobFeel::PLAIN);
    assert_eq!(bound.with_feel(feel).feel(), feel);
}

#[test]
fn a_macro_holds_one_to_eight_presses() {
    assert_eq!(Macro::new(&[]), None);
    assert_eq!(
        Macro::new(&[press(ConsumerUsage::MUTE); Macro::STEPS + 1]),
        None
    );
    assert_eq!(
        Macro::new(&[
            press(ConsumerUsage::MUTE),
            Report::released(ReportId::Consumer)
        ]),
        None
    );
    let undo = Report::Keyboard(
        KeyboardReport::chord(Modifiers::LEFT_GUI, &[KeyCode::Z])
            .unwrap_or(KeyboardReport::RELEASED),
    );
    let steps = [press(ConsumerUsage::PLAY_PAUSE), undo, undo];
    assert_eq!(
        Macro::new(&steps).map(|steps| steps.presses().collect::<Vec<_>>()),
        Some(Vec::from(steps))
    );
    assert_eq!(
        Macro::new(&[undo; Macro::STEPS]).map(|steps| steps.presses().count()),
        Some(Macro::STEPS)
    );
}

#[test]
fn a_profile_needs_between_one_and_eight_layers() {
    assert_eq!(profile(&[], &[], 0), Err(ProfileFault::NoLayer));
    assert_eq!(
        profile(&[layer("Mode"); Profile::LAYERS + 1], &[], 0),
        Err(ProfileFault::TooManyLayers)
    );
    let full = profile(&[layer("Mode"); Profile::LAYERS], &[], 7);
    assert_eq!(full.as_ref().map(Profile::layer_count), Ok(8));
    assert_eq!(full.as_ref().map(Profile::home), Ok(7));
    assert_eq!(full.as_ref().map(Profile::name), Ok(name("Test")));
}

#[test]
fn a_profile_holds_at_most_eight_macros() {
    let step = Macro::new(&[press(ConsumerUsage::MUTE)]);
    let macros: Vec<Macro> = step.into_iter().cycle().take(Profile::MACROS + 1).collect();
    assert_eq!(
        profile(&[layer("Mode")], &macros, 0),
        Err(ProfileFault::TooManyMacros)
    );
    let held = profile(&[layer("Mode")], &macros[..Profile::MACROS], 0);
    assert_eq!(held.as_ref().map(Profile::macro_count), Ok(8));
    assert_eq!(
        held.as_ref().map(|profile| profile.macro_at(7).copied()),
        Ok(step)
    );
    assert_eq!(held.as_ref().map(|profile| profile.macro_at(8)), Ok(None));
}

#[test]
fn the_home_layer_has_to_exist() {
    let layers = [layer("One"), layer("Two")];
    assert_eq!(
        profile(&layers, &[], 2),
        Err(ProfileFault::HomeLayer { home: 2 })
    );
    assert!(profile(&layers, &[], 1).is_ok());
}

#[test]
fn a_layer_reference_has_to_name_a_layer_of_the_profile() {
    let jump =
        |target| layer("Jump").bind(Trigger::SwipeLeft, Action::Layer(LayerChange::To(target)));
    assert_eq!(
        profile(&[layer("Home"), jump(2)], &[], 0),
        Err(ProfileFault::LayerReference {
            layer: 1,
            trigger: Trigger::SwipeLeft,
            target: 2
        })
    );
    assert!(profile(&[layer("Home"), jump(0)], &[], 0).is_ok());
    assert!(profile(&[layer("Home"), jump(1)], &[], 0).is_ok());
    let relative = layer("Step")
        .bind(Trigger::SwipeLeft, Action::Layer(LayerChange::Next))
        .bind(Trigger::SwipeRight, Action::Layer(LayerChange::Previous));
    assert!(profile(&[relative], &[], 0).is_ok());
}

#[test]
fn a_macro_reference_has_to_name_a_macro_of_the_profile() {
    let run = |target| layer("Run").bind(Trigger::DoubleTap, Action::Macro(target));
    let macros: Vec<Macro> = Macro::new(&[press(ConsumerUsage::MUTE)])
        .into_iter()
        .collect();
    assert_eq!(
        profile(&[run(0)], &[], 0),
        Err(ProfileFault::MacroReference {
            layer: 0,
            trigger: Trigger::DoubleTap,
            target: 0
        })
    );
    assert_eq!(
        profile(&[layer("Home"), run(1)], &macros, 0),
        Err(ProfileFault::MacroReference {
            layer: 1,
            trigger: Trigger::DoubleTap,
            target: 1
        })
    );
    assert!(profile(&[run(0)], &macros, 0).is_ok());
}

#[test]
fn the_first_fault_in_layer_and_trigger_order_is_reported() {
    let faulty = layer("Faulty")
        .bind(Trigger::PowerKey, Action::Macro(5))
        .bind(Trigger::Tap, Action::Layer(LayerChange::To(9)));
    assert_eq!(
        profile(&[layer("Home"), faulty], &[], 0),
        Err(ProfileFault::LayerReference {
            layer: 1,
            trigger: Trigger::Tap,
            target: 9
        })
    );
}

#[test]
fn a_binding_that_sends_a_report_has_to_press_something() {
    for action in [
        Action::Keys(KeyboardReport::RELEASED),
        Action::Pointer(PointerReport::RELEASED),
    ] {
        let empty = layer("Empty")
            .bind(Trigger::Tap, MUTE)
            .bind(Trigger::DoubleTap, action);
        assert_eq!(
            profile(&[layer("Home"), empty], &[], 0),
            Err(ProfileFault::EmptyStroke {
                layer: 1,
                trigger: Trigger::DoubleTap
            })
        );
    }
    let shift = KeyboardReport::chord(Modifiers::LEFT_SHIFT, &[]).map(Action::Keys);
    let pan = Action::Pointer(PointerReport {
        pan: Axis::clamped(-1),
        ..PointerReport::RELEASED
    });
    let pressing = layer("Pressing")
        .bind(Trigger::Tap, shift.unwrap_or(Action::None))
        .bind(Trigger::SwipeUp, pan);
    assert_eq!(shift.map(|_| ()), Some(()));
    assert!(profile(&[pressing], &[], 0).is_ok());
}

#[test]
fn a_profile_returns_its_layers_in_order() {
    let layers = [layer("One"), layer("Two").temporary(), layer("Three")];
    let built = profile(&layers, &[], 0);
    for (index, expected) in (0_u8..).zip(layers) {
        assert_eq!(
            built.as_ref().map(|profile| profile.layer(index).copied()),
            Ok(Some(expected))
        );
    }
    assert_eq!(built.as_ref().map(|profile| profile.layer(3)), Ok(None));
    assert_eq!(
        built.as_ref().map(|profile| profile.layer(u8::MAX)),
        Ok(None)
    );
}

#[test]
fn layer_changes_wrap_at_both_ends() {
    let built = profile(&[layer("One"), layer("Two"), layer("Three")], &[], 0);
    let changed = |current, change| {
        built
            .as_ref()
            .map(|profile| profile.changed(current, change))
    };
    assert_eq!(changed(0, LayerChange::Next), Ok(1));
    assert_eq!(changed(2, LayerChange::Next), Ok(0));
    assert_eq!(changed(1, LayerChange::Previous), Ok(0));
    assert_eq!(changed(0, LayerChange::Previous), Ok(2));
    assert_eq!(changed(0, LayerChange::To(2)), Ok(2));
    assert_eq!(changed(2, LayerChange::To(2)), Ok(2));
}

#[test]
fn a_change_from_a_missing_layer_leads_home() {
    let built = profile(&[layer("One"), layer("Two"), layer("Three")], &[], 1);
    let changed = |current, change| {
        built
            .as_ref()
            .map(|profile| profile.changed(current, change))
    };
    assert_eq!(changed(7, LayerChange::Next), Ok(1));
    assert_eq!(changed(7, LayerChange::Previous), Ok(1));
}
