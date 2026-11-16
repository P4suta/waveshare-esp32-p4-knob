use crate::{
    pace::{RESTART_PAUSE_US, pause, pause_ms},
    ports::{PanelFault, PanelIo, Timebase},
    state::{Scene, System},
};
use co5300::{Brightness, PARAMETER_CAPACITY, RESET, ResetStep, Step, start};
use core::convert::Infallible;
use device_core::{
    app::View,
    binding::{Page, Profile},
    settings::Settings,
    system::SystemRows,
};
use device_ui::{
    canvas::{Canvas, PIXELS},
    icon::Icon,
    screen::{Entry, KeyGrid, LayerView, RingMenu, SystemList, ValueList},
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
    profile: &Profile,
    scene: Scene,
) -> Result<(), PanelFault> {
    let mut canvas = Canvas::new(pixels);
    match scene.view {
        View::Layer(layer) => {
            if let Some(shown) = profile.layer(layer) {
                let name = shown.name();
                LayerView {
                    layer: Entry {
                        icon: shown.icon(),
                        label: name.as_str(),
                    },
                    index: layer,
                    count: profile.layer_count(),
                    level: None,
                }
                .draw(&mut canvas);
            }
        }
        View::Menu { chosen } => {
            let layers = || (0..profile.layer_count()).filter_map(|index| profile.layer(index));
            let mut names = [None; Profile::LAYERS];
            for (name, layer) in names.iter_mut().zip(layers()) {
                *name = Some(layer.name());
            }
            let mut entries = [Entry {
                icon: Icon::Info,
                label: "",
            }; Profile::LAYERS];
            let mut count = 0;
            for ((entry, name), layer) in
                entries.iter_mut().zip(names.iter().flatten()).zip(layers())
            {
                *entry = Entry {
                    icon: layer.icon(),
                    label: name.as_str(),
                };
                count += 1;
            }
            RingMenu {
                entries: entries.get(..count).unwrap_or(&[]),
                chosen: usize::from(chosen),
            }
            .draw(&mut canvas);
        }
        View::System { chosen } => {
            SystemList {
                rows: SystemRows::of(profile).as_slice(),
                chosen,
                settings: scene.settings,
            }
            .draw(&mut canvas);
        }
        View::Values { setting, chosen } => ValueList { setting, chosen }.draw(&mut canvas),
        View::Keys { page, chosen } => {
            if let Some(held) = profile.page(page) {
                let title = held.name();
                let keys = || (0..held.key_count()).filter_map(|index| held.key(index));
                let mut names = [None; Page::KEYS];
                for (name, key) in names.iter_mut().zip(keys()) {
                    *name = Some(key.name());
                }
                let mut entries = [Entry {
                    icon: Icon::Info,
                    label: "",
                }; Page::KEYS];
                let mut count = 0;
                for ((entry, name), key) in
                    entries.iter_mut().zip(names.iter().flatten()).zip(keys())
                {
                    *entry = Entry {
                        icon: key.icon(),
                        label: name.as_str(),
                    };
                    count += 1;
                }
                KeyGrid {
                    title: title.as_str(),
                    keys: entries.get(..count).unwrap_or(&[]),
                    more: profile.page_count() > 1,
                    chosen: usize::from(chosen),
                }
                .draw(&mut canvas);
            }
        }
    }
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
    profile: &Profile,
    settings: Settings,
) -> Infallible {
    let mut scene = Scene {
        view: View::Layer(profile.home()),
        settings,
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
                if show(&mut panel, pixels, profile, scene).await.is_err() {
                    break;
                }
                scene = system.scene.wait().await;
            }
        }
        pause(time, RESTART_PAUSE_US).await;
    }
}
