//! The links that carry the reports to a host.

/// One link that can carry the reports to a host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    /// The USB port.
    Usb,
    /// The radio of the coprocessor.
    Radio,
}

/// The link that takes the releases when the carrying link changes, given the link that carried and whether a host holds each link.
///
/// A link whose host stays would keep every key that was down, so it takes the releases before the next link starts.
#[must_use]
pub const fn handover(carrying: Option<Transport>, usb: bool, radio: bool) -> Option<Transport> {
    match carrying {
        Some(Transport::Usb) if usb => carrying,
        Some(Transport::Radio) if radio => carrying,
        Some(Transport::Usb | Transport::Radio) | None => None,
    }
}

/// The link that carries the reports, given whether a host holds each link.
///
/// The USB link comes first, because its host is the one that the cable joins.
#[must_use]
pub const fn carrier(usb: bool, radio: bool) -> Option<Transport> {
    if usb {
        Some(Transport::Usb)
    } else if radio {
        Some(Transport::Radio)
    } else {
        None
    }
}
