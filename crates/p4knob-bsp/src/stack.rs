/// The stack of the main task, where the firmware keeps the future of the device tasks.
///
/// A profile takes 2,806 bytes, and the serial task decodes a written profile record on this stack under the future.
/// The coming ports add tasks to that future, so the stack grew from 40 KiB, as `docs/adr/give-the-main-stack-64-kib-and-keep-the-task-future-at-an-eighth.md` records.
pub const MAIN_STACK_BYTES: u32 = 64 * 1024;

/// The most bytes that the future of the device tasks takes, an eighth of the main stack.
///
/// The tasks borrow every large buffer, so the future holds no frame, and the rest of the stack holds the decode of a profile.
pub const TASKS_FUTURE_BYTES: u32 = MAIN_STACK_BYTES / 8;
