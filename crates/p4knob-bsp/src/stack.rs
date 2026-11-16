/// The stack of the main task, where the firmware keeps the future of the device tasks.
pub const MAIN_STACK_BYTES: u32 = 16 * 1024;

/// The most bytes that the future of the device tasks takes, a quarter of the main stack.
///
/// The tasks borrow every large buffer, so the future holds no frame.
pub const TASKS_FUTURE_BYTES: u32 = MAIN_STACK_BYTES / 4;
