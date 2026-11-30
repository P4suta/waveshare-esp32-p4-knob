use device_core::hid::{KeyCode, Modifiers};
use knobctl::typing::{Layout, stroke};

fn plain(usage: u8) -> Option<(Modifiers, KeyCode)> {
    KeyCode::new(usage).map(|key| (Modifiers::NONE, key))
}

fn shifted(usage: u8) -> Option<(Modifiers, KeyCode)> {
    KeyCode::new(usage).map(|key| (Modifiers::LEFT_SHIFT, key))
}

#[test]
fn letters_digits_and_the_space_take_the_same_keys_on_both_layouts() {
    for layout in [Layout::Us, Layout::Jis] {
        assert_eq!(stroke('a', layout), plain(0x04));
        assert_eq!(stroke('z', layout), plain(0x1D));
        assert_eq!(stroke('Q', layout), shifted(0x14));
        assert_eq!(stroke('1', layout), plain(0x1E));
        assert_eq!(stroke('9', layout), plain(0x26));
        assert_eq!(stroke('0', layout), plain(0x27));
        assert_eq!(stroke(' ', layout), plain(0x2C));
        assert_eq!(stroke('?', layout), shifted(0x38));
    }
}

#[test]
fn the_american_layout_types_its_symbols_by_their_legends() {
    for (character, expected) in [
        ('@', shifted(0x1F)),
        ('^', shifted(0x23)),
        ('&', shifted(0x24)),
        ('(', shifted(0x26)),
        ('_', shifted(0x2D)),
        ('=', plain(0x2E)),
        ('[', plain(0x2F)),
        ('}', shifted(0x30)),
        ('\\', plain(0x31)),
        ('|', shifted(0x31)),
        (':', shifted(0x33)),
        ('"', shifted(0x34)),
        ('`', plain(0x35)),
        ('~', shifted(0x35)),
    ] {
        assert_eq!(stroke(character, Layout::Us), expected, "{character:?}");
    }
    for byte in 0x20..=0x7E_u8 {
        assert!(
            stroke(char::from(byte), Layout::Us).is_some(),
            "{:?}",
            char::from(byte)
        );
    }
}

#[test]
fn the_japanese_layout_types_its_symbols_at_their_own_keys() {
    for (character, expected) in [
        ('"', shifted(0x1F)),
        ('&', shifted(0x23)),
        ('\'', shifted(0x24)),
        (')', shifted(0x26)),
        ('=', shifted(0x2D)),
        ('^', plain(0x2E)),
        ('~', shifted(0x2E)),
        ('|', shifted(0x89)),
        ('@', plain(0x2F)),
        ('`', shifted(0x2F)),
        ('[', plain(0x30)),
        ('{', shifted(0x30)),
        ('+', shifted(0x33)),
        (':', plain(0x34)),
        ('*', shifted(0x34)),
        (']', plain(0x32)),
        ('}', shifted(0x32)),
    ] {
        assert_eq!(stroke(character, Layout::Jis), expected, "{character:?}");
    }
    for byte in (0x20..=0x7E_u8).filter(|byte| !matches!(byte, b'\\' | b'_')) {
        assert!(
            stroke(char::from(byte), Layout::Jis).is_some(),
            "{:?}",
            char::from(byte)
        );
    }
}

#[test]
fn a_character_that_the_layout_types_differently_on_each_host_or_no_ascii_has_no_stroke() {
    assert_eq!(stroke('\\', Layout::Jis), None);
    assert_eq!(stroke('_', Layout::Jis), None);
    for layout in [Layout::Us, Layout::Jis] {
        assert_eq!(stroke('\n', layout), None);
        assert_eq!(stroke('\u{7F}', layout), None);
        assert_eq!(stroke('é', layout), None);
    }
}
