use p4knob_bsp::{
    card::REGULATOR_CHANNEL,
    pins::{CARD_CLOCK, CARD_COMMAND, CARD_DATA},
};

/// The board helper of the publisher, which claims the regulator channel when the card runs without the wireless link.
const HELPER: &str = include_str!(
    "../../../.agents/skills/waveshare-esp32-p4-knob/references/upstream/knob/examples/esp-idf/common/knob_board/knob_board.c"
);
/// The device definition of the publisher, which names the wires of the card slot.
const DEVICES: &str = include_str!(
    "../../../.agents/skills/waveshare-esp32-p4-knob/references/upstream/boards/boards/esp32_p4_knob_touch_amoled_1_75/board_devices.yaml"
);

/// The number after a key on the first line that starts with the key.
fn number_after(text: &str, key: &str) -> Option<u8> {
    text.lines().find_map(|line| {
        line.trim()
            .strip_prefix(key)?
            .trim()
            .trim_end_matches(';')
            .parse()
            .ok()
    })
}

#[test]
fn the_card_regulator_channel_is_the_one_that_the_publisher_claims_for_the_card() {
    assert_eq!(
        number_after(HELPER, "s_sdcard_override.sub_cfg.sdmmc.ldo_chan_id ="),
        Some(REGULATOR_CHANNEL)
    );
}

#[test]
fn the_card_wires_are_the_pins_of_the_card_device_of_the_publisher() {
    let card = DEVICES
        .split("- name: fs_sdcard")
        .nth(1)
        .and_then(|rest| rest.split("- name:").next())
        .unwrap_or_default();
    assert!(
        !card.is_empty(),
        "the device definition names the card device"
    );
    assert_eq!(number_after(card, "clk:"), Some(CARD_CLOCK.pin.number()));
    assert_eq!(number_after(card, "cmd:"), Some(CARD_COMMAND.pin.number()));
    for (index, wire) in CARD_DATA.iter().enumerate() {
        assert_eq!(
            number_after(card, &format!("d{index}:")),
            Some(wire.pin.number()),
            "{}",
            wire.name
        );
    }
}
