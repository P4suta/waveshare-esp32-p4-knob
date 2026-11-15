use device_core::registry::DESK;
use device_preview::{
    board::{Bench, Key, Turn},
    image::{SIDE, window_pixels},
    input::{Wheel, catch_up_us, point},
    replay::{play, session, take},
    script::Step,
};
use minifb::{Key as WindowKey, KeyRepeat, MouseButton, MouseMode, Window, WindowOptions};
use std::{io, num::NonZeroU32, time::Instant};

const TITLE: &str = "Knob: wheel or arrows turn, mouse touches, B and P press, L links, Esc closes";
/// How often the window shows the panel in one second.
const UPDATES_PER_SECOND: usize = 60;

/// What the person at the window holds between two updates.
struct Desk {
    wheel: Wheel,
    linked: bool,
}

/// Plays what the window took since its last update on the bench.
fn input(bench: &mut Bench<'_>, window: &Window, desk: &mut Desk) -> io::Result<()> {
    let wheel = window
        .get_scroll_wheel()
        .and_then(|(_, vertical)| desk.wheel.turn(vertical));
    if let Some((turn, detents)) = wheel {
        (0..detents).try_for_each(|_| bench.detent(turn))?;
    }
    for (key, turn) in [
        (WindowKey::Right, Turn::Clockwise),
        (WindowKey::Left, Turn::Counterclockwise),
    ] {
        if window.is_key_pressed(key, KeyRepeat::Yes) {
            bench.detent(turn)?;
        }
    }
    for (key, side_key) in [(WindowKey::B, Key::Boot), (WindowKey::P, Key::Power)] {
        if window.is_key_pressed(key, KeyRepeat::No) {
            bench.press(side_key)?;
        }
    }
    if window.is_key_pressed(WindowKey::L, KeyRepeat::No) {
        desk.linked = !desk.linked;
        bench.link(desk.linked)?;
    }
    let finger = window
        .get_mouse_down(MouseButton::Left)
        .then(|| window.get_mouse_pos(MouseMode::Discard))
        .flatten()
        .and_then(|(x, y)| point(x, y));
    bench.finger(finger);
    Ok(())
}

/// Shows the panel in a window after the steps of a script, and prints each output as a log line.
///
/// The link to the host starts raised, so the first turn already prints its reports.
/// The bench clock follows the wall clock while the window stays open.
pub fn show(steps: &[Step], frames: Option<NonZeroU32>) -> io::Result<()> {
    let side = usize::from(SIDE);
    session(&DESK, |bench| {
        play(bench, steps)?;
        let mut desk = Desk {
            wheel: Wheel::default(),
            linked: true,
        };
        bench.link(desk.linked)?;
        let mut window =
            Window::new(TITLE, side, side, WindowOptions::default()).map_err(io::Error::other)?;
        window.set_target_fps(UPDATES_PER_SECOND);
        let mut pixels = vec![0_u32; side * side];
        let started = Instant::now();
        let origin = bench.now_us();
        let mut updates = 0_u32;
        while window.is_open()
            && !window.is_key_down(WindowKey::Escape)
            && frames.is_none_or(|limit| updates < limit.get())
        {
            input(bench, &window, &mut desk)?;
            let passed = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX);
            let wanted = origin.saturating_add(passed);
            bench.advance_us(catch_up_us(bench.now_us(), wanted))?;
            let taken = take(bench)?;
            for line in &taken.lines {
                println!("{line}");
            }
            if let Some(frame) = taken.frame {
                pixels = window_pixels(&frame).map_err(io::Error::other)?;
            }
            window
                .update_with_buffer(&pixels, side, side)
                .map_err(io::Error::other)?;
            updates = updates.saturating_add(1);
        }
        Ok(())
    })
}
