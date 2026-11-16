use crate::{
    pace::{RESTART_PAUSE_US, pause, pause_ms},
    ports::{PanelFault, PanelIo, Timebase},
    slots::Slots,
    state::{Scene, System},
};
use co5300::{Brightness, PARAMETER_CAPACITY, RESET, ResetStep, Step, start};
use core::convert::Infallible;
use device_core::{app::View, settings::Settings};
use device_ui::{
    canvas::{Canvas, PIXELS},
    scene,
};

/// The bytes of one frame as the panel takes it, two per pixel.
pub const FRAME_BYTES: usize = 2 * PIXELS;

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

/// Draws the scene into the frame of the panel and shows it.
///
/// The screens draw upright, and the copy to the panel turns them by the rotation of the settings.
async fn show(
    panel: &mut impl PanelIo,
    pixels: &mut [u8; PIXELS],
    slots: Slots<'_>,
    scene: Scene,
) -> Result<(), PanelFault> {
    let mut canvas = Canvas::new(pixels);
    let profile = slots.get(scene.slot).unwrap_or(slots.first());
    scene::draw(
        &mut canvas,
        profile,
        scene.view,
        scene.settings,
        scene.volume,
    );
    let frame = panel.frame();
    if frame.len() != FRAME_BYTES {
        return Err(PanelFault);
    }
    let (pairs, _) = frame.as_chunks_mut::<2>();
    let turned = canvas.turned_pixels(scene.settings.rotation());
    for (bytes, pixel) in pairs.iter_mut().zip(turned) {
        *bytes = pixel.to_le_bytes();
    }
    panel.present().await
}

/// The brightness that the settings ask of the panel.
fn brightness(settings: Settings) -> Brightness {
    Brightness::percent(settings.brightness().value()).unwrap_or(Brightness::FULL)
}

/// Starts the panel and shows the scene that the core is in, with the brightness of its settings.
///
/// A panel that takes no start, no brightness, or no frame starts again after a pause, with the scene of that time.
pub async fn display_task(
    system: &System,
    time: &impl Timebase,
    mut panel: impl PanelIo,
    pixels: &mut [u8; PIXELS],
    slots: Slots<'_>,
    settings: Settings,
) -> Infallible {
    let mut scene = Scene {
        view: View::Layer(slots.first().home()),
        settings,
        slot: 0,
        volume: None,
    };
    loop {
        if let Some(entered) = system.scene.try_take() {
            scene = entered;
        }
        let mut taken = brightness(scene.settings);
        if begin(&mut panel, time, taken).await.is_ok() {
            loop {
                if let Some(entered) = system.scene.try_take() {
                    scene = entered;
                }
                let wanted = brightness(scene.settings);
                if wanted != taken {
                    let command = wanted.command();
                    if panel.write(command.opcode(), command.parameters()).is_err() {
                        break;
                    }
                    taken = wanted;
                }
                if show(&mut panel, pixels, slots, scene).await.is_err() {
                    break;
                }
                scene = system.scene.wait().await;
            }
        }
        pause(time, RESTART_PAUSE_US).await;
    }
}
