use crate::support::{Clock, fakes};
use device_core::registry::DESK;
use device_runtime::run;

/// The most bytes that the tasks hold between two polls.
///
/// The firmware keeps the future on its main stack of 16 KiB, so the tasks borrow every large buffer.
const RUN_BYTES: usize = 4096;

#[test]
fn the_run_future_stays_within_its_size_bound() {
    let clock = Clock::new();
    let (board, _wires) = fakes(&clock);
    let future = run(board, &DESK);
    let bytes = size_of_val(&future);
    assert!(bytes <= RUN_BYTES, "{bytes}");
    assert!(bytes > 0);
}
