use crate::{
    binding::{Action, Layer, LayerChange, Name, Profile, Trigger},
    hid::{Axis, ConsumerUsage, PointerReport},
};

const fn name(text: &str) -> Name {
    match Name::new(text) {
        Some(name) => name,
        None => unreachable!(),
    }
}

const fn profile(name: Name, layers: [Option<Layer>; Profile::LAYERS], home: u8) -> Profile {
    match Profile::assemble(name, layers, [None; Profile::MACROS], home) {
        Ok(profile) => profile,
        Err(_) => unreachable!(),
    }
}

const fn wheel(lines: i32) -> Action {
    Action::Pointer(PointerReport {
        wheel: Axis::clamped(lines),
        ..PointerReport::RELEASED
    })
}

const fn pan(columns: i32) -> Action {
    Action::Pointer(PointerReport {
        pan: Axis::clamped(columns),
        ..PointerReport::RELEASED
    })
}

/// Binds the layer changes that every layer of a built-in profile shares.
///
/// Each side key repeats one path gesture, so a layer change never depends on a path alone.
const fn switching(layer: Layer) -> Layer {
    layer
        .bind(Trigger::SwipeLeft, Action::Layer(LayerChange::Next))
        .bind(Trigger::SwipeRight, Action::Layer(LayerChange::Previous))
        .bind(Trigger::BootKey, Action::Layer(LayerChange::Next))
        .bind(Trigger::PowerKey, Action::Layer(LayerChange::Previous))
}

const VOLUME: Layer = switching(
    Layer::new(name("Volume"))
        .bind(
            Trigger::Clockwise,
            Action::Consumer(ConsumerUsage::VOLUME_INCREMENT),
        )
        .bind(
            Trigger::Counterclockwise,
            Action::Consumer(ConsumerUsage::VOLUME_DECREMENT),
        )
        .bind(
            Trigger::HeldClockwise,
            Action::Consumer(ConsumerUsage::SCAN_NEXT_TRACK),
        )
        .bind(
            Trigger::HeldCounterclockwise,
            Action::Consumer(ConsumerUsage::SCAN_PREVIOUS_TRACK),
        )
        .bind(Trigger::Tap, Action::Consumer(ConsumerUsage::MUTE))
        .bind(
            Trigger::DoubleTap,
            Action::Consumer(ConsumerUsage::PLAY_PAUSE),
        ),
);

const SCROLL: Layer = switching(
    Layer::new(name("Scroll"))
        .bind(Trigger::Clockwise, wheel(-1))
        .bind(Trigger::Counterclockwise, wheel(1))
        .bind(Trigger::HeldClockwise, pan(1))
        .bind(Trigger::HeldCounterclockwise, pan(-1)),
);

const MEDIA: Layer = switching(
    Layer::new(name("Media"))
        .bind(
            Trigger::Clockwise,
            Action::Consumer(ConsumerUsage::SCAN_NEXT_TRACK),
        )
        .bind(
            Trigger::Counterclockwise,
            Action::Consumer(ConsumerUsage::SCAN_PREVIOUS_TRACK),
        )
        .bind(
            Trigger::HeldClockwise,
            Action::Consumer(ConsumerUsage::VOLUME_INCREMENT),
        )
        .bind(
            Trigger::HeldCounterclockwise,
            Action::Consumer(ConsumerUsage::VOLUME_DECREMENT),
        )
        .bind(Trigger::Tap, Action::Consumer(ConsumerUsage::PLAY_PAUSE)),
);

/// The profile that the device runs before a host or a card supplies one.
///
/// The compiler checks its names and references, because an invalid entry fails the constant evaluation.
pub const DESK: Profile = profile(
    name("Desk"),
    [
        Some(VOLUME),
        Some(SCROLL),
        Some(MEDIA),
        None,
        None,
        None,
        None,
        None,
    ],
    0,
);
