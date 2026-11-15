use crate::{
    binding::{Action, KnobFeel, Layer, LayerChange, Name, Profile, Trigger},
    hid::{Axis, ConsumerUsage, KeyCode, KeyboardReport, Modifiers, PointerReport},
    icon::Icon,
};

const fn name(text: &str) -> Name {
    match Name::new(text) {
        Some(name) => name,
        None => unreachable!(),
    }
}

/// One stroke of a key under the given modifiers.
const fn chord(modifiers: Modifiers, key: KeyCode) -> Action {
    match KeyboardReport::chord(modifiers, &[key]) {
        Some(report) => Action::Keys(report),
        None => unreachable!(),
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
        .with_icon(Icon::VolumeUp)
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
        .with_icon(Icon::SwapVert)
        .with_feel(KnobFeel::PLAIN.accelerated())
        .bind(Trigger::Clockwise, wheel(-1))
        .bind(Trigger::Counterclockwise, wheel(1))
        .bind(Trigger::HeldClockwise, pan(1))
        .bind(Trigger::HeldCounterclockwise, pan(-1)),
);

const MEDIA: Layer = switching(
    Layer::new(name("Media"))
        .with_icon(Icon::PlayPause)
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

const ZOOM: Layer = switching(
    Layer::new(name("Zoom"))
        .with_icon(Icon::ZoomIn)
        .bind(
            Trigger::Clockwise,
            chord(Modifiers::LEFT_GUI, KeyCode::EQUAL),
        )
        .bind(
            Trigger::Counterclockwise,
            chord(Modifiers::LEFT_GUI, KeyCode::MINUS),
        ),
);

const HISTORY: Layer = switching(
    Layer::new(name("History"))
        .with_icon(Icon::Undo)
        .bind(
            Trigger::Clockwise,
            chord(Modifiers::LEFT_GUI.with(Modifiers::LEFT_SHIFT), KeyCode::Z),
        )
        .bind(
            Trigger::Counterclockwise,
            chord(Modifiers::LEFT_GUI, KeyCode::Z),
        ),
);

const BRIGHTNESS: Layer = switching(
    Layer::new(name("Brightness"))
        .with_icon(Icon::LightMode)
        .bind(
            Trigger::Clockwise,
            Action::Consumer(ConsumerUsage::DISPLAY_BRIGHTNESS_INCREMENT),
        )
        .bind(
            Trigger::Counterclockwise,
            Action::Consumer(ConsumerUsage::DISPLAY_BRIGHTNESS_DECREMENT),
        )
        .bind(Trigger::HeldClockwise, chord(Modifiers::NONE, KeyCode::F15))
        .bind(
            Trigger::HeldCounterclockwise,
            chord(Modifiers::NONE, KeyCode::F14),
        ),
);

const JOG: Layer = switching(
    Layer::new(name("Jog"))
        .with_icon(Icon::SwapHoriz)
        .bind(
            Trigger::Clockwise,
            chord(Modifiers::NONE, KeyCode::RIGHT_ARROW),
        )
        .bind(
            Trigger::Counterclockwise,
            chord(Modifiers::NONE, KeyCode::LEFT_ARROW),
        )
        .bind(
            Trigger::HeldClockwise,
            chord(Modifiers::NONE, KeyCode::DOWN_ARROW),
        )
        .bind(
            Trigger::HeldCounterclockwise,
            chord(Modifiers::NONE, KeyCode::UP_ARROW),
        ),
);

const SWITCH: Layer = switching(
    Layer::new(name("Switch"))
        .with_icon(Icon::Tab)
        .bind(
            Trigger::Clockwise,
            chord(Modifiers::LEFT_CONTROL, KeyCode::TAB),
        )
        .bind(
            Trigger::Counterclockwise,
            chord(
                Modifiers::LEFT_CONTROL.with(Modifiers::LEFT_SHIFT),
                KeyCode::TAB,
            ),
        )
        .bind(
            Trigger::HeldClockwise,
            chord(Modifiers::LEFT_CONTROL, KeyCode::RIGHT_ARROW),
        )
        .bind(
            Trigger::HeldCounterclockwise,
            chord(Modifiers::LEFT_CONTROL, KeyCode::LEFT_ARROW),
        ),
);

/// The profile that the device runs before a host or a card supplies one.
///
/// The compiler checks its names and references, because an invalid entry fails the constant evaluation.
pub const DESK: Profile = match Profile::new(
    name("Desk"),
    &[
        VOLUME, SCROLL, MEDIA, ZOOM, HISTORY, BRIGHTNESS, JOG, SWITCH,
    ],
    &[],
    0,
) {
    Ok(profile) => profile,
    Err(_) => unreachable!(),
};
