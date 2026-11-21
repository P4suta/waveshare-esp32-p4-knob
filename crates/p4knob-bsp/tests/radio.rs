use device_core::{
    radio::{Advertisement, Hosts, Peer, Radio, RadioAsk, RadioEvent, Slot, address},
    settings::RadioHost,
};
use p4knob_bsp::radio::pair;

const CHIP: [u8; 6] = [0x24, 0x0a, 0xc4, 0x12, 0x34, 0x56];
const EARLIER: Peer = Peer {
    random: false,
    address: [0x11, 0x22, 0x33, 0x44, 0x55, 0x66],
};
const OTHER: Peer = Peer {
    random: true,
    address: [0xc1, 0x22, 0x33, 0x44, 0x55, 0x77],
};

/// A radio whose first slot holds a bond at count 2 and whose second slot holds another at count 5, after the first choice of the first slot.
fn bonded() -> Radio {
    let mut radio = Radio::new(
        CHIP,
        Hosts {
            slots: [
                Slot {
                    count: 2,
                    peer: Some(EARLIER),
                },
                Slot {
                    count: 5,
                    peer: Some(OTHER),
                },
                Slot {
                    count: 0,
                    peer: None,
                },
            ],
        },
        RadioHost::First,
    );
    let _ = radio.take(RadioEvent::Choose(RadioHost::First));
    radio
}

fn pairing_advertising(host: RadioHost, count: u8) -> RadioAsk {
    RadioAsk::Advertise(Advertisement {
        address: address(CHIP, host, count),
        discoverable: true,
    })
}

#[test]
fn a_second_pairing_of_the_chosen_host_advertises_the_next_count_alone() {
    let mut radio = bonded();
    assert_eq!(
        pair(&mut radio, RadioHost::First).as_slice(),
        [pairing_advertising(RadioHost::First, 3)]
    );
    assert_eq!(
        pair(&mut radio, RadioHost::First).as_slice(),
        [pairing_advertising(RadioHost::First, 3)],
        "the earlier count never advertises between the choice and the pairing"
    );
}

#[test]
fn a_pairing_that_replaced_a_held_choice_advertises_that_pairing_alone() {
    let mut radio = bonded();
    assert_eq!(
        pair(&mut radio, RadioHost::Second).as_slice(),
        [pairing_advertising(RadioHost::Second, 6)],
        "the bonded host of the second slot never meets its own count"
    );
}

#[test]
fn a_pairing_under_a_central_asks_for_one_disconnect() {
    let mut radio = bonded();
    let _ = pair(&mut radio, RadioHost::First);
    let _ = radio.take(RadioEvent::Connected);
    assert_eq!(
        pair(&mut radio, RadioHost::First).as_slice(),
        [RadioAsk::Disconnect],
        "the advertising waits for the loss that the disconnect asks for"
    );
}
