use crate::{
    pace::{RESTART_PAUSE_US, pause, pause_ms},
    ports::{PanelFault, PanelIo, Timebase},
    state::System,
};
use co5300::{Brightness, PARAMETER_CAPACITY, RESET, ResetStep, Step, start};
use core::convert::Infallible;
use device_core::{
    binding::{Action, Layer, Profile, Trigger},
    hid::ConsumerUsage,
};
use device_ui::{
    canvas::{Canvas, PIXELS},
    icon::Icon,
    screen::{Entry, LayerView},
};

/// The bytes of one frame as the panel takes it, two per pixel.
pub const FRAME_BYTES: usize = 2 * PIXELS;

/// Chooses the icon of a layer from what its clockwise step does.
fn icon(layer: &Layer) -> Icon {
    match layer.action(Trigger::Clockwise) {
        Action::Consumer(
            ConsumerUsage::VOLUME_INCREMENT | ConsumerUsage::VOLUME_DECREMENT | ConsumerUsage::MUTE,
        ) => Icon::VolumeUp,
        Action::Consumer(_) => Icon::PlayPause,
        Action::Pointer(_) => Icon::SwapVert,
        Action::Keys(_) | Action::Macro(_) => Icon::Keyboard,
        Action::Layer(_) | Action::None => Icon::Info,
    }
}

/// Resets the panel and starts it with the given brightness.
///
/// The identity bytes serve diagnostics alone, so a read that fails stops no start.
/// The publisher's driver stops there, and every other failed step stops this start too.
async fn begin(
    panel: &mut impl PanelIo,
    time: &impl Timebase,
    brightness: Brightness,
) -> Result<(), PanelFault> {
    for step in RESET {
        match step {
            ResetStep::Line { asserted } => panel.reset(asserted)?,
            ResetStep::Wait { ms } => pause_ms(time, ms).await,
        }
    }
    for step in start(brightness) {
        match step {
            Step::Wait { ms } => pause_ms(time, ms).await,
            Step::Read { opcode, length } => {
                let mut identity = [0; PARAMETER_CAPACITY];
                if let Some(bytes) = identity.get_mut(..usize::from(length)) {
                    let _diagnostic = panel.read(opcode, bytes);
                }
            }
            Step::Write(command) => panel.write(command.opcode(), command.parameters())?,
            Step::Stream => panel.stream()?,
        }
    }
    Ok(())
}

/// Draws the layer into the frame of the panel and shows it.
async fn show(
    panel: &mut impl PanelIo,
    pixels: &mut [u8; PIXELS],
    profile: &Profile,
    layer: u8,
) -> Result<(), PanelFault> {
    let mut canvas = Canvas::new(pixels);
    if let Some(shown) = profile.layer(layer) {
        let name = shown.name();
        LayerView {
            layer: Entry {
                icon: icon(shown),
                label: name.as_str(),
            },
            index: layer,
            count: profile.layer_count(),
            level: None,
        }
        .draw(&mut canvas);
    }
    let frame = panel.frame();
    if frame.len() != FRAME_BYTES {
        return Err(PanelFault);
    }
    let (pairs, _) = frame.as_chunks_mut::<2>();
    for (bytes, pixel) in pairs.iter_mut().zip(canvas.panel_pixels()) {
        *bytes = pixel.to_le_bytes();
    }
    panel.present().await
}

/// Starts the panel and shows the layer that the core is in.
///
/// A panel that takes no start or no frame starts again after a pause, with the layer of that time.
pub async fn display_task(
    system: &System,
    time: &impl Timebase,
    mut panel: impl PanelIo,
    pixels: &mut [u8; PIXELS],
    profile: &Profile,
    brightness: Brightness,
) -> Infallible {
    let mut layer = profile.home();
    loop {
        if begin(&mut panel, time, brightness).await.is_ok() {
            loop {
                if let Some(entered) = system.layer.try_take() {
                    layer = entered;
                }
                if show(&mut panel, pixels, profile, layer).await.is_err() {
                    break;
                }
                layer = system.layer.wait().await;
            }
        }
        pause(time, RESTART_PAUSE_US).await;
    }
}
