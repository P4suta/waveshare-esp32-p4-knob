pub mod audio;
pub mod board;
pub mod broker;
pub mod bus;
pub mod card;
pub mod console;
pub mod display;
pub mod ffi;
pub mod link;
pub mod motor;
pub mod network_time;
pub mod order;
pub mod output;
pub mod panel;
pub mod program;
pub mod radio;
pub mod sampler;
pub mod serial;
pub mod store;
pub mod time;
pub mod update;
pub mod wifi;

/// The mark of the source that the firmware build of `xtask` hands each program, which the image check finds in the image.
const SOURCE_MARK: &str = match option_env!("KNOB_SOURCE_MARK") {
    Some(mark) => mark,
    None => "knob-source=unknown;",
};
/// The bytes before the source in the mark, counted without a copy of the text in the image.
const SOURCE_PREFIX_BYTES: usize = "knob-source=".len();

/// The commit of the source of the program, with `-dirty` when the build saw a changed tree.
///
/// The program reads the whole mark at run time, so the linker keeps the bytes that the image check reads.
#[must_use]
pub fn source() -> &'static str {
    let mark = core::hint::black_box(SOURCE_MARK);
    mark.get(SOURCE_PREFIX_BYTES..mark.len().saturating_sub(1))
        .unwrap_or("unknown")
}
