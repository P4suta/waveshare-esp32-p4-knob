use device_core::registry::DESK;
use device_preview::board::{Rig, canvas, fakes};
use device_runtime::run;
use device_ui::canvas::PIXELS;
use p4knob_bsp::stack::TASKS_FUTURE_BYTES;
use std::io;

/// The most bytes that the tasks hold between two polls, which the board crate sets for the main stack.
const RUN_BYTES: usize = TASKS_FUTURE_BYTES as usize;

#[test]
fn the_run_future_stays_within_its_size_bound() -> io::Result<()> {
    let rig = Rig::new();
    let (board, _wires) = fakes(&rig);
    let mut pixels = vec![0; PIXELS];
    let future = run(board, &DESK, canvas(&mut pixels)?);
    let bytes = size_of_val(&future);
    assert!(bytes <= RUN_BYTES, "{bytes}");
    assert!(bytes > 0);
    Ok(())
}
