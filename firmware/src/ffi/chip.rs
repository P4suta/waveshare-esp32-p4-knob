#![expect(
    unsafe_code,
    reason = "the framework reports chip identity and memory through C alone"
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
