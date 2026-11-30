//! The key and the modifiers that type one printable ASCII character under the keyboard layout of the host.
//!
//! The usages come from version 1.5 of the USB usage tables for human interface devices, which name each key by its position on the American layout.

use device_core::hid::{KeyCode, Modifiers};

/// The keyboard layout that the host applies to the key positions of the reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Layout {
    /// The American layout, whose legends the usage tables name.
    #[default]
    Us,
    /// The Japanese layout, whose key positions this module infers from common Japanese keyboards without a source that confirms them.
    Jis,
}

/// The modifiers and the key of one stroke that types the character, or none for a character that the layout doesn't type.
///
/// The Japanese layout types neither the backslash nor the underscore, whose keys and modifiers on macOS no source settles.
#[must_use]
pub fn stroke(character: char, layout: Layout) -> Option<(Modifiers, KeyCode)> {
    let byte = u8::try_from(u32::from(character)).ok()?;
    let (shift, usage) = match byte {
        b'a'..=b'z' => (false, 0x04 + (byte - b'a')),
        b'A'..=b'Z' => (true, 0x04 + (byte - b'A')),
        b'1'..=b'9' => (false, 0x1E + (byte - b'1')),
        b'0' => (false, 0x27),
        b' ' => (false, 0x2C),
        b'!' => (true, 0x1E),
        b'#' => (true, 0x20),
        b'$' => (true, 0x21),
        b'%' => (true, 0x22),
        b'-' => (false, 0x2D),
        b';' => (false, 0x33),
        b',' => (false, 0x36),
        b'<' => (true, 0x36),
        b'.' => (false, 0x37),
        b'>' => (true, 0x37),
        b'/' => (false, 0x38),
        b'?' => (true, 0x38),
        other => match layout {
            Layout::Us => american(other)?,
            Layout::Jis => japanese(other)?,
        },
    };
    let modifiers = if shift {
        Modifiers::LEFT_SHIFT
    } else {
        Modifiers::NONE
    };
    KeyCode::new(usage).map(|key| (modifiers, key))
}

/// The symbols whose keys differ between the layouts, with whether each takes the shift, on the American layout.
const fn american(byte: u8) -> Option<(bool, u8)> {
    Some(match byte {
        b'@' => (true, 0x1F),
        b'^' => (true, 0x23),
        b'&' => (true, 0x24),
        b'*' => (true, 0x25),
        b'(' => (true, 0x26),
        b')' => (true, 0x27),
        b'_' => (true, 0x2D),
        b'=' => (false, 0x2E),
        b'+' => (true, 0x2E),
        b'[' => (false, 0x2F),
        b'{' => (true, 0x2F),
        b']' => (false, 0x30),
        b'}' => (true, 0x30),
        b'\\' => (false, 0x31),
        b'|' => (true, 0x31),
        b':' => (true, 0x33),
        b'\'' => (false, 0x34),
        b'"' => (true, 0x34),
        b'`' => (false, 0x35),
        b'~' => (true, 0x35),
        _ => return None,
    })
}

/// The same symbols on the Japanese layout, whose keys right of the letters carry other legends and whose yen key carries the vertical bar.
const fn japanese(byte: u8) -> Option<(bool, u8)> {
    Some(match byte {
        b'"' => (true, 0x1F),
        b'&' => (true, 0x23),
        b'\'' => (true, 0x24),
        b'(' => (true, 0x25),
        b')' => (true, 0x26),
        b'=' => (true, 0x2D),
        b'^' => (false, 0x2E),
        b'~' => (true, 0x2E),
        b'|' => (true, 0x89),
        b'@' => (false, 0x2F),
        b'`' => (true, 0x2F),
        b'[' => (false, 0x30),
        b'{' => (true, 0x30),
        b']' => (false, 0x32),
        b'}' => (true, 0x32),
        b'+' => (true, 0x33),
        b':' => (false, 0x34),
        b'*' => (true, 0x34),
        _ => return None,
    })
}
