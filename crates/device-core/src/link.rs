//! The links that carry the reports to a host.

/// One link that can carry the reports to a host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    /// The USB port.
    Usb,
    /// The radio of the coprocessor.
    Radio,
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
