use device_core::link::{Transport, carrier};

#[test]
fn the_usb_link_carries_the_reports_while_a_host_holds_it() {
    assert_eq!(carrier(true, false), Some(Transport::Usb));
    assert_eq!(
        carrier(true, true),
        Some(Transport::Usb),
        "the USB link comes first"
    );
}

#[test]
fn the_radio_link_carries_the_reports_without_a_usb_host() {
    assert_eq!(carrier(false, true), Some(Transport::Radio));
}

#[test]
fn no_link_carries_the_reports_without_a_host_on_either() {
    assert_eq!(carrier(false, false), None);
}
