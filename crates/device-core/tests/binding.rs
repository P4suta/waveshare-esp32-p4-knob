use device_core::{
    binding::{
        Action, ActionFault, Hold, KnobFeel, Layer, LayerChange, Macro, Name, Page, Profile,
        ProfileChange, ProfileFault, SoftKey, Trigger,
    },
    hid::{
        Axis, ConsumerReport, ConsumerUsage, KeyCode, KeyboardReport, Modifiers, PointerReport,
        Report, ReportId,
    },
    icon::Icon,
    midi::{Channel, Controller, Data, Encoding, MidiAction, Velocity},
};

const VOLUME_UP: Action = Action::Consumer(ConsumerUsage::VOLUME_INCREMENT);
const VOLUME_DOWN: Action = Action::Consumer(ConsumerUsage::VOLUME_DECREMENT);
const MUTE: Action = Action::Consumer(ConsumerUsage::MUTE);

#[test]
fn a_layer_that_turns_the_volume_on_a_knob_step_shows_the_host_volume() {
    let volume = Layer::new(name("Volume")).bind(
        Trigger::Clockwise,
        Action::Consumer(ConsumerUsage::VOLUME_INCREMENT),
    );
    let quieter = Layer::new(name("Quieter")).bind(
        Trigger::HeldCounterclockwise,
        Action::Consumer(ConsumerUsage::VOLUME_DECREMENT),
    );
    let tapped = Layer::new(name("Tapped")).bind(
        Trigger::Tap,
        Action::Consumer(ConsumerUsage::VOLUME_INCREMENT),
    );
    let scroll =
        Layer::new(name("Scroll")).bind(Trigger::Clockwise, Action::Consumer(ConsumerUsage::MUTE));
    assert!(volume.turns_volume());
    assert!(quieter.turns_volume());
    assert!(!tapped.turns_volume(), "a tap turns no knob");
    assert!(!scroll.turns_volume());
    assert!(
        device_core::registry::DESK
            .layer(0)
            .is_some_and(Layer::turns_volume)
    );
}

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
            Trigger::SwipeUp,
            Trigger::SwipeDown,
            Trigger::SwipeLeft,
            Trigger::SwipeRight,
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
            | Trigger::SwipeUp
            | Trigger::SwipeDown
            | Trigger::SwipeLeft
            | Trigger::SwipeRight => Action::None,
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
        .bind(Trigger::SwipeRight, Action::Macro(5))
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

fn key(text: &str, action: Action) -> SoftKey {
    SoftKey::new(name(text), Icon::Keyboard, action)
}

fn page(text: &str, keys: &[SoftKey]) -> Page {
    Page::new(name(text), keys).unwrap_or_else(|| unreachable!("test pages are valid"))
}

#[test]
fn a_soft_key_holds_its_name_its_icon_and_its_action() {
    let cut = SoftKey::new(name("Cut"), Icon::Undo, MUTE);
    assert_eq!(cut.name(), name("Cut"));
    assert_eq!(cut.icon(), Icon::Undo);
    assert_eq!(cut.action(), MUTE);
}

#[test]
fn a_page_holds_one_to_five_keys_in_order() {
    let keys = [
        key("One", VOLUME_UP),
        key("Two", VOLUME_DOWN),
        key("Three", MUTE),
        key("Four", VOLUME_UP),
        key("Five", VOLUME_DOWN),
        key("Six", MUTE),
    ];
    assert_eq!(Page::KEYS, 5);
    assert_eq!(Page::new(name("Edit"), &[]), None);
    assert_eq!(Page::new(name("Edit"), &keys), None);
    for count in 1..=Page::KEYS {
        let held = Page::new(name("Edit"), &keys[..count]);
        assert!(held.is_some(), "{count} keys");
        let Some(held) = held else { continue };
        assert_eq!(held.name(), name("Edit"));
        assert_eq!(usize::from(held.key_count()), count);
        for (index, expected) in keys[..count].iter().enumerate() {
            let index = u8::try_from(index).unwrap_or(u8::MAX);
            assert_eq!(held.key(index), Some(expected));
        }
        assert_eq!(held.key(u8::try_from(count).unwrap_or(u8::MAX)), None);
    }
}

#[test]
fn a_profile_holds_up_to_four_pages_in_order() -> Result<(), ProfileFault> {
    let plain = profile(&[layer("Volume")], &[], 0)?;
    assert_eq!(plain.page_count(), 0);
    assert_eq!(plain.page(0), None);

    let pages = [
        page("First", &[key("One", MUTE)]),
        page("Second", &[key("Two", VOLUME_UP)]),
        page("Third", &[key("Three", VOLUME_DOWN)]),
        page("Fourth", &[key("Four", MUTE)]),
        page("Fifth", &[key("Five", MUTE)]),
    ];
    assert_eq!(Profile::PAGES, 4);
    assert_eq!(plain.with_pages(&pages), Err(ProfileFault::TooManyPages));
    let paged = plain.with_pages(&pages[..4])?;
    assert_eq!(paged.page_count(), 4);
    for (index, expected) in pages[..4].iter().enumerate() {
        assert_eq!(
            paged.page(u8::try_from(index).unwrap_or(u8::MAX)),
            Some(expected)
        );
    }
    assert_eq!(paged.page(4), None);
    assert_eq!(paged.layer_count(), 1, "the pages replaced a layer");
    assert_eq!(plain.with_pages(&[])?.page_count(), 0);
    Ok(())
}

#[test]
fn the_action_of_a_soft_key_fits_the_profile_like_a_bound_action() -> Result<(), ProfileFault> {
    let steps = Macro::new(&[press(ConsumerUsage::MUTE)]);
    assert!(steps.is_some());
    let macros: Vec<Macro> = steps.into_iter().collect();
    let plain = profile(&[layer("Volume"), layer("Scroll")], &macros, 0)?;
    let fine = page(
        "Fine",
        &[
            key("Layer", Action::Layer(LayerChange::To(1))),
            key("Macro", Action::Macro(0)),
            key("Next", Action::Layer(LayerChange::Next)),
        ],
    );
    assert!(plain.with_pages(&[fine]).is_ok());
    let released = KeyboardReport::chord(Modifiers::NONE, &[]);
    assert!(released.is_some());
    for (action, fault) in [
        (Action::Layer(LayerChange::To(2)), ActionFault::Layer(2)),
        (Action::Macro(1), ActionFault::Macro(1)),
        (
            Action::Keys(released.unwrap_or(KeyboardReport::RELEASED)),
            ActionFault::EmptyStroke,
        ),
        (
            Action::Pointer(PointerReport::RELEASED),
            ActionFault::EmptyStroke,
        ),
    ] {
        let faulty = page("Faulty", &[key("Fine", MUTE), key("Faulty", action)]);
        assert_eq!(
            plain.with_pages(&[fine, faulty]),
            Err(ProfileFault::Key {
                page: 1,
                key: 1,
                fault
            }),
            "{action:?}"
        );
    }
    Ok(())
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
fn a_change_from_or_to_a_missing_layer_leads_home() {
    let built = profile(&[layer("One"), layer("Two"), layer("Three")], &[], 1);
    let changed = |current, change| {
        built
            .as_ref()
            .map(|profile| profile.changed(current, change))
    };
    assert_eq!(changed(7, LayerChange::Next), Ok(1));
    assert_eq!(changed(7, LayerChange::Previous), Ok(1));
    assert_eq!(
        changed(0, LayerChange::To(3)),
        Ok(1),
        "the layer just past the last one is missing"
    );
    assert_eq!(changed(0, LayerChange::To(u8::MAX)), Ok(1));
}

fn hold() -> Hold {
    Hold::new(Modifiers::LEFT_GUI, KeyCode::TAB, KeyCode::LEFT_ARROW)
        .unwrap_or_else(|| unreachable!("the test hold names a modifier"))
}

#[test]
fn a_hold_names_its_modifiers_and_its_two_keys_and_needs_a_modifier() {
    assert_eq!(Hold::new(Modifiers::NONE, KeyCode::TAB, KeyCode::TAB), None);
    let hold = hold();
    assert_eq!(hold.modifiers(), Modifiers::LEFT_GUI);
    assert_eq!(hold.opens(), KeyCode::TAB);
    assert_eq!(hold.moves(), KeyCode::LEFT_ARROW);
}

#[test]
fn a_step_under_a_modifier_contact_alone_binds_a_hold() {
    assert_eq!(
        Trigger::ALL.map(Trigger::is_held),
        [
            false, false, true, true, false, false, false, false, false, false
        ]
    );
    for trigger in Trigger::ALL {
        let switch = layer("Switch").bind(trigger, Action::Hold(hold()));
        let built = profile(&[layer("Plain"), switch], &[], 0);
        if trigger.is_held() {
            assert!(built.is_ok(), "{trigger:?}");
        } else {
            assert_eq!(
                built,
                Err(ProfileFault::Unheld { layer: 1, trigger }),
                "{trigger:?}"
            );
        }
    }
}

#[test]
fn a_soft_key_keeps_no_hold() -> Result<(), ProfileFault> {
    let plain = profile(&[layer("Volume")], &[], 0)?;
    let faulty = page(
        "Faulty",
        &[key("Fine", MUTE), key("Hold", Action::Hold(hold()))],
    );
    assert_eq!(
        plain.with_pages(&[faulty]),
        Err(ProfileFault::Key {
            page: 0,
            key: 1,
            fault: ActionFault::Unheld
        })
    );
    Ok(())
}

fn relative() -> Action {
    Action::Midi(MidiAction::Relative {
        controller: Controller::new(16).unwrap_or_else(|| unreachable!("16 is a controller")),
        encoding: Encoding::TwosComplement,
    })
}

fn note() -> Action {
    Action::Midi(MidiAction::Note {
        note: Data::new(36).unwrap_or_else(|| unreachable!("36 is a note")),
        velocity: Velocity::new(100).unwrap_or_else(|| unreachable!("100 is a velocity")),
    })
}

#[test]
fn a_relative_control_change_binds_to_the_knob_steps_alone() -> Result<(), ProfileFault> {
    for trigger in Trigger::ALL {
        let built = profile(&[layer("Mixer").bind(trigger, relative())], &[], 0);
        if trigger.is_step() {
            assert!(built.is_ok(), "{trigger:?}");
        } else {
            assert_eq!(
                built.err(),
                Some(ProfileFault::Unstepped { layer: 0, trigger }),
                "{trigger:?}"
            );
        }
        assert!(
            profile(&[layer("Pads").bind(trigger, note())], &[], 0).is_ok(),
            "a note binds to {trigger:?}"
        );
    }
    let keyed = |action| {
        Page::new(
            name("Pads"),
            &[SoftKey::new(name("Pad"), Icon::Info, action)],
        )
        .ok_or(ProfileFault::NoLayer)
        .and_then(|page| profile(&[layer("Pads")], &[], 0)?.with_pages(&[page]))
    };
    assert_eq!(
        keyed(relative()).err(),
        Some(ProfileFault::Key {
            page: 0,
            key: 0,
            fault: ActionFault::Unstepped
        })
    );
    assert!(keyed(note()).is_ok(), "a soft key plays a note");
    Ok(())
}

#[test]
fn a_profile_action_names_one_of_the_four_slots() {
    for slot in 0..4 {
        assert!(
            profile(
                &[layer("Switch").bind(Trigger::Tap, Action::Profile(ProfileChange::To(slot)))],
                &[],
                0
            )
            .is_ok(),
            "slot {slot}"
        );
    }
    assert_eq!(
        profile(
            &[layer("Switch").bind(Trigger::Tap, Action::Profile(ProfileChange::To(4)))],
            &[],
            0
        )
        .err(),
        Some(ProfileFault::SlotReference {
            layer: 0,
            trigger: Trigger::Tap,
            slot: 4
        })
    );
    let keyed = Page::new(
        name("Slots"),
        &[SoftKey::new(
            name("Far"),
            Icon::Info,
            Action::Profile(ProfileChange::To(9)),
        )],
    )
    .ok_or(ProfileFault::NoLayer)
    .and_then(|page| profile(&[layer("Switch")], &[], 0)?.with_pages(&[page]));
    assert_eq!(
        keyed.err(),
        Some(ProfileFault::Key {
            page: 0,
            key: 0,
            fault: ActionFault::Slot(9)
        })
    );
}

#[test]
fn a_layer_sends_on_the_first_channel_until_it_names_another() {
    assert_eq!(layer("Plain").channel(), Channel::FIRST);
    let ten = Channel::new(10).unwrap_or_else(|| unreachable!("10 is a channel"));
    let drums = layer("Drums").with_channel(ten);
    assert_eq!(drums.channel(), ten);
    assert_eq!(drums.name(), layer("Drums").name());
}
