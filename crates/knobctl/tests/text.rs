use device_core::{
    binding::{Action, Hold, KnobFeel, Layer, LayerChange, Name, Profile, Trigger},
    hid::{ConsumerUsage, KeyCode, KeyboardReport, Modifiers},
    icon::Icon,
    midi::{Channel, Data, MidiAction},
    registry::DESK,
};
use knobctl::text::{TextFault, from_text, to_text};

fn name(text: &str) -> Name {
    Name::new(text).unwrap_or_else(|| unreachable!("the test names are valid"))
}

#[test]
fn the_built_in_profile_turns_into_text_and_back_unchanged() {
    let text = to_text(&DESK);
    assert!(text.as_ref().is_ok_and(|text| text.contains("[[layer]]")));
    assert_eq!(text.and_then(|text| from_text(&text)), Ok(DESK));
}

#[test]
fn a_written_text_builds_the_profile_that_code_builds() {
    let text = r#"
name = "Editor"
home = "Edit"

[[layer]]
name = "Edit"
icon = "Undo"
strokes = 2
inverted = true
haptic = false
accelerates = true

[layer.bindings]
clockwise = { keys = { modifiers = ["left_gui", "left_shift"], keys = ["z"] } }
counterclockwise = { keys = { modifiers = ["left_gui"], keys = ["z"] } }
tap = { consumer = "mute" }
double_tap = { host = 7 }
held_clockwise = { hold = { modifiers = ["left_gui"], opens = "tab", moves = "tab" } }
swipe_left = { layer = "next" }
swipe_right = { consumer = "0x238" }
"#;
    let undo = KeyboardReport::chord(Modifiers::LEFT_GUI, &[KeyCode::Z]);
    let redo = KeyboardReport::chord(
        Modifiers::from_bits(Modifiers::LEFT_GUI.bits() | Modifiers::LEFT_SHIFT.bits()),
        &[KeyCode::Z],
    );
    let hold = Hold::new(Modifiers::LEFT_GUI, KeyCode::TAB, KeyCode::TAB);
    let feel = KnobFeel::new(true, 2, false).map(KnobFeel::accelerated);
    let pan = ConsumerUsage::new(0x238);
    let (Some(undo), Some(redo), Some(hold), Some(feel), Some(pan)) = (undo, redo, hold, feel, pan)
    else {
        unreachable!("the test reports are valid");
    };
    let layer = Layer::new(name("Edit"))
        .with_icon(Icon::Undo)
        .with_feel(feel)
        .bind(Trigger::Clockwise, Action::Keys(redo))
        .bind(Trigger::Counterclockwise, Action::Keys(undo))
        .bind(Trigger::Tap, Action::Consumer(ConsumerUsage::MUTE))
        .bind(Trigger::DoubleTap, Action::Host(7))
        .bind(Trigger::HeldClockwise, Action::Hold(hold))
        .bind(Trigger::SwipeLeft, Action::Layer(LayerChange::Next))
        .bind(Trigger::SwipeRight, Action::Consumer(pan));
    let built = Profile::new(name("Editor"), &[layer], &[], 0);
    assert_eq!(from_text(text), built.map_err(|_| TextFault::Profile));
}

#[test]
fn a_text_with_an_unknown_name_is_refused_with_that_name() {
    let text = r#"
name = "Test"
home = "Volume"

[[layer]]
name = "Volume"
icon = "Undo"
strokes = 1

[layer.bindings]
clockwise = { consumer = "louder" }
"#;
    assert_eq!(
        from_text(text),
        Err(TextFault::Name {
            kind: "consumer usage",
            name: "louder".to_owned(),
        })
    );
    let unknown_trigger = text.replace("clockwise =", "sideways =");
    assert_eq!(
        from_text(&unknown_trigger),
        Err(TextFault::Name {
            kind: "trigger",
            name: "sideways".to_owned(),
        })
    );
    let unknown_home = text
        .replace("home = \"Volume\"", "home = \"Scroll\"")
        .replace("louder", "mute");
    assert_eq!(
        from_text(&unknown_home),
        Err(TextFault::Name {
            kind: "layer",
            name: "Scroll".to_owned(),
        })
    );
}

#[test]
fn a_profile_with_a_midi_binding_or_channel_turns_into_no_text_until_the_text_form_names_them() {
    let note = Action::Midi(MidiAction::Program(
        Data::new(5).unwrap_or_else(|| unreachable!("5 is a program")),
    ));
    let bound = Layer::new(name("Pads")).bind(Trigger::Tap, note);
    let channeled = Layer::new(name("Pads"))
        .with_channel(Channel::new(10).unwrap_or_else(|| unreachable!("10 is a channel")));
    for layer in [bound, channeled] {
        let profile = Profile::new(name("Pads"), &[layer], &[], 0)
            .unwrap_or_else(|fault| unreachable!("the pad profile is valid: {fault:?}"));
        assert_eq!(to_text(&profile), Err(TextFault::Midi));
    }
}
