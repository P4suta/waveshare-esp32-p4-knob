use crate::{
    ffi::{chip, guard},
    sampler::Sampler,
};
use device_core::diagnostics::{ProgramCounters, ProgramStart};
use device_runtime::ports::ProgramIo;

/// The program port, which holds the start of each part and reads the counters of the sampler, the guard, and the stack of the device tasks.
///
/// The start comes from the values that the start line of the console prints, so the page and the console agree.
/// The device tasks run on the main task, so the stack of the calling task is the main stack.
pub struct Program {
    start: ProgramStart,
}

impl Program {
    #[must_use]
    pub const fn new(start: ProgramStart) -> Self {
        Self { start }
    }
}

impl ProgramIo for Program {
    fn start(&self) -> ProgramStart {
        self.start
    }

    fn counters(&mut self) -> ProgramCounters {
        ProgramCounters {
            reads: Sampler::reads(),
            lost: Sampler::lost(),
            repairs: guard::repairs(),
            stack_free: Some(chip::own_stack_free()),
        }
    }
}
