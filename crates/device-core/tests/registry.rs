use device_core::{
    binding::{Action, KnobFeel, Layer, LayerChange, Macro, Profile, Trigger},
    hid::{Axis, ConsumerUsage, PointerReport},
    profile::{RECORD_CAPACITY, decode, encode},
    registry::DESK,
};

const NEXT_LAYER: Action = Action::Layer(LayerChange::Next);
const PREVIOUS_LAYER: Action = Action::Layer(LayerChange::Previous);

fn layers(profile: &Profile) -> Vec<Layer> {
    (0..profile.layer_count())
        .filter_map(|index| profile.layer(index).copied())
        .collect()
}

fn bound(layer: &Layer) -> Vec<(Trigger, Action)> {
    Trigger::ALL
        .into_iter()
        .map(|trigger| (trigger, layer.action(trigger)))
        .filter(|(_, action)| *action != Action::None)
        .collect()
}

fn wheel(lines: i32) -> Action {
    Action::Pointer(PointerReport {
        wheel: Axis::clamped(lines),
        ..PointerReport::RELEASED
    })
}

fn pan(columns: i32) -> Action {
    Action::Pointer(PointerReport {
        pan: Axis::clamped(columns),
        ..PointerReport::RELEASED
    })
}

#[test]
fn the_desk_profile_passes_the_checks_of_any_profile() {
    let macros: Vec<Macro> = (0..DESK.macro_count())
        .filter_map(|index| DESK.macro_at(index).copied())
        .collect();
    assert_eq!(
        Profile::new(DESK.name(), &layers(&DESK), &macros, DESK.home()),
        Ok(DESK)
    );
    assert_eq!(DESK.name().as_str(), "Desk");
    assert_eq!(DESK.home(), 0);
}

#[test]
fn the_desk_profile_survives_its_record() {
    let mut out = [0_u8; RECORD_CAPACITY];
    let length = encode(&DESK, &mut out);
    assert!(length.is_ok());
    assert_eq!(decode(&out[..length.unwrap_or(0)]), Ok(DESK));
}

#[test]
fn the_desk_profile_starts_with_volume_scroll_and_media() {
    let names: Vec<String> = layers(&DESK)
        .iter()
        .map(|layer| layer.name().as_str().to_owned())
        .collect();
    assert_eq!(names, ["Volume", "Scroll", "Media"]);
    for layer in layers(&DESK) {
        assert_eq!(layer.feel(), KnobFeel::PLAIN, "{}", layer.name().as_str());
        assert!(!layer.is_temporary());
    }
}

#[test]
fn the_volume_layer_turns_the_volume_and_holds_the_track_keys() {
    assert_eq!(
        DESK.layer(0).map(bound),
        Some(Vec::from([
            (
                Trigger::Clockwise,
                Action::Consumer(ConsumerUsage::VOLUME_INCREMENT)
            ),
            (
                Trigger::Counterclockwise,
                Action::Consumer(ConsumerUsage::VOLUME_DECREMENT)
            ),
            (
                Trigger::HeldClockwise,
                Action::Consumer(ConsumerUsage::SCAN_NEXT_TRACK)
            ),
            (
                Trigger::HeldCounterclockwise,
                Action::Consumer(ConsumerUsage::SCAN_PREVIOUS_TRACK)
            ),
            (Trigger::Tap, Action::Consumer(ConsumerUsage::MUTE)),
            (
                Trigger::DoubleTap,
                Action::Consumer(ConsumerUsage::PLAY_PAUSE)
            ),
            (Trigger::SwipeLeft, NEXT_LAYER),
            (Trigger::SwipeRight, PREVIOUS_LAYER),
            (Trigger::BootKey, NEXT_LAYER),
            (Trigger::PowerKey, PREVIOUS_LAYER),
        ]))
    );
}

#[test]
fn the_scroll_layer_scrolls_down_clockwise_and_pans_while_held() {
    assert_eq!(
        DESK.layer(1).map(bound),
        Some(Vec::from([
            (Trigger::Clockwise, wheel(-1)),
            (Trigger::Counterclockwise, wheel(1)),
            (Trigger::HeldClockwise, pan(1)),
            (Trigger::HeldCounterclockwise, pan(-1)),
            (Trigger::SwipeLeft, NEXT_LAYER),
            (Trigger::SwipeRight, PREVIOUS_LAYER),
            (Trigger::BootKey, NEXT_LAYER),
            (Trigger::PowerKey, PREVIOUS_LAYER),
        ]))
    );
}

#[test]
fn the_media_layer_skips_tracks_and_holds_the_volume_keys() {
    assert_eq!(
        DESK.layer(2).map(bound),
        Some(Vec::from([
            (
                Trigger::Clockwise,
                Action::Consumer(ConsumerUsage::SCAN_NEXT_TRACK)
            ),
            (
                Trigger::Counterclockwise,
                Action::Consumer(ConsumerUsage::SCAN_PREVIOUS_TRACK)
            ),
            (
                Trigger::HeldClockwise,
                Action::Consumer(ConsumerUsage::VOLUME_INCREMENT)
            ),
            (
                Trigger::HeldCounterclockwise,
                Action::Consumer(ConsumerUsage::VOLUME_DECREMENT)
            ),
            (Trigger::Tap, Action::Consumer(ConsumerUsage::PLAY_PAUSE)),
            (Trigger::SwipeLeft, NEXT_LAYER),
            (Trigger::SwipeRight, PREVIOUS_LAYER),
            (Trigger::BootKey, NEXT_LAYER),
            (Trigger::PowerKey, PREVIOUS_LAYER),
        ]))
    );
}

#[test]
fn every_path_gesture_has_a_second_route_in_its_layer() {
    let paths = [
        Trigger::SwipeUp,
        Trigger::SwipeDown,
        Trigger::SwipeLeft,
        Trigger::SwipeRight,
    ];
    for layer in layers(&DESK) {
        let routes = bound(&layer);
        for (path, action) in routes.iter().filter(|(trigger, _)| paths.contains(trigger)) {
            assert!(
                routes
                    .iter()
                    .any(|(trigger, other)| !paths.contains(trigger) && other == action),
                "{} binds {path:?} alone",
                layer.name().as_str()
            );
        }
    }
}
