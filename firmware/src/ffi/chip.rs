#![expect(
    unsafe_code,
    reason = "the framework reports chip identity, free memory, and the free stack of a task through C alone"
)]

use esp_idf_svc::sys;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChipReport {
    pub cores: u8,
    pub revision: u16,
    pub free_heap_bytes: u32,
}

impl ChipReport {
    #[must_use]
    pub fn read() -> Self {
        let mut info = sys::esp_chip_info_t::default();
        // SAFETY: `info` is a valid, writable structure for the duration of the call.
        unsafe { sys::esp_chip_info(&mut info) };
        // SAFETY: the function reads allocator counters and takes no arguments.
        let free_heap_bytes = unsafe { sys::esp_get_free_heap_size() };
        Self {
            cores: info.cores,
            revision: info.revision,
            free_heap_bytes,
        }
    }
}

/// The fewest bytes that have stayed free on the stack of the main task since it started, or none without that task.
#[must_use]
pub fn main_stack_free() -> Option<u32> {
    // SAFETY: the name is a valid NUL-terminated string, and the function only reads the task list.
    let task = unsafe { sys::xTaskGetHandle(c"main".as_ptr()) };
    if task.is_null() {
        return None;
    }
    // SAFETY: `task` names the main task, which runs as long as the program does.
    Some(unsafe { sys::uxTaskGetStackHighWaterMark(task) })
}
