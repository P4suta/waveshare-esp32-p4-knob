use device_core::registry::DESK;
use device_preview::board::{Memory, Rig, Slots, canvas, fakes, slots};
use device_runtime::{System, run};
use device_ui::canvas::PIXELS;
use p4knob_bsp::stack::TASKS_FUTURE_BYTES;
use std::io;

/// The most bytes that the tasks hold between two polls, which the board crate sets for the main stack.
const RUN_BYTES: usize = TASKS_FUTURE_BYTES as usize;

#[test]
fn the_run_future_stays_within_its_size_bound() -> io::Result<()> {
    let rig = Rig::new();
    let (mut board, _wires) = fakes(&rig);
    let profiles = slots(&mut board.profiles, DESK);
    let slots = Slots::new(&profiles).ok_or_else(|| io::Error::other("no first profile"))?;
    let mut memory = Memory::new();
    let mut pixels = vec![0; PIXELS];
    let system = System::new();
    let future = run(board, &system, slots, canvas(&mut pixels)?, memory.lend()?);
    let bytes = size_of_val(&future);
    let shared = size_of::<System>();
    assert!(
        bytes + shared <= RUN_BYTES,
        "the future takes {bytes} bytes and the shared state {shared} bytes"
    );
    assert!(bytes > 0);
    Ok(())
}
