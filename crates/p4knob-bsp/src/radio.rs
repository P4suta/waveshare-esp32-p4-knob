//! The steps that a radio thread takes for the orders of its port.

use device_core::{
    radio::{Hosts, Radio, RadioAsk, RadioEvent},
    settings::RadioHost,
};

/// The most asks that one order leaves: those of a choice and those of a pairing.
const CAPACITY: usize = 6;

/// The status of a confirmation of the stack for a send that left, `ESP_GATT_OK` of the framework.
pub const SENT: u32 = 0x00;
/// The status of a confirmation of the stack for a notification that it queued on a channel that became congested, `ESP_GATT_CONGESTED`.
pub const QUEUED: u32 = 0x8F;

/// What started the present run of the program, as the reset reason of the framework names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartCause {
    /// The supply came up.
    PowerOn,
    /// The reset line of the chip, which the bridge of the console drives.
    Pin,
    /// A restart of the program itself.
    Software,
    /// A panic, a watchdog, or a brownout.
    Fault,
    /// Any other cause.
    Other,
}

/// Whether a failed first start of the coprocessor restarts the program, so the next run resets the coprocessor and transfers its firmware again.
///
/// The component takes the firmware once in each run, and a device failed a share of first starts with a time-out of the card bus.
/// A run that a restart or a fault began keeps the schedule of tries, so a coprocessor that never answers restarts the board once at most.
#[must_use]
pub const fn restart_after_failed_start(cause: StartCause) -> bool {
    matches!(cause, StartCause::PowerOn | StartCause::Pin)
}

/// Whether the stack carries a notification whose confirmation names this status.
///
/// The stack drops a notification on a channel that was already congested and names `ESP_GATT_BUSY`.
/// Each other status names a send that never left, as does a send without a confirmation.
#[must_use]
pub const fn carried(status: u32) -> bool {
    matches!(status, SENT | QUEUED)
}

/// The addresses of the bonds that the stack keeps out of its eviction: the peer of each slot.
///
/// The stack evicts the oldest disconnected bond beyond its limit, so a stranger that paired and left evicts a stranger first.
pub fn protected(hosts: &Hosts) -> impl Iterator<Item = [u8; 6]> + '_ {
    hosts
        .slots
        .iter()
        .filter_map(|slot| slot.peer)
        .map(|peer| peer.address)
}

/// The asks of one order, in the order that the thread carries them out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Steps {
    asks: [RadioAsk; CAPACITY],
    count: usize,
}

impl Steps {
    const fn new() -> Self {
        Self {
            asks: [RadioAsk::Disconnect; CAPACITY],
            count: 0,
        }
    }

    /// The asks in order.
    #[must_use]
    pub fn as_slice(&self) -> &[RadioAsk] {
        self.asks.get(..self.count).unwrap_or(&self.asks)
    }

    /// Takes one ask after the earlier ones, which replaces an earlier advertising and repeats no disconnect.
    fn take(&mut self, ask: RadioAsk) {
        match ask {
            RadioAsk::Advertise(_) => self.drop_advertising(),
            RadioAsk::Disconnect if self.as_slice().contains(&RadioAsk::Disconnect) => return,
            RadioAsk::Disconnect
            | RadioAsk::Accept(_)
            | RadioAsk::Keep(_)
            | RadioAsk::Forget(_)
            | RadioAsk::Link(_) => {}
        }
        if let Some(slot) = self.asks.get_mut(self.count) {
            *slot = ask;
            self.count += 1;
        }
    }

    fn drop_advertising(&mut self) {
        let mut kept = 0;
        for index in 0..self.count {
            let ask = self.asks.get(index).copied();
            if let Some(ask) = ask.filter(|ask| !matches!(ask, RadioAsk::Advertise(_)))
                && let Some(slot) = self.asks.get_mut(kept)
            {
                *slot = ask;
                kept += 1;
            }
        }
        self.count = kept;
    }
}

/// Pairs a new host in the place of the host that the port chose last.
///
/// The choice of that host goes first, so a pairing that replaced a held choice pairs that host.
/// Without a central, the choice and the pairing each ask for an advertising, and the steps keep the advertising of the pairing alone.
/// No bonded host of the earlier count of a slot then reconnects between the two.
pub fn pair(radio: &mut Radio, host: RadioHost) -> Steps {
    let mut steps = Steps::new();
    for event in [RadioEvent::Choose(host), RadioEvent::Pair] {
        for ask in radio.take(event).as_slice() {
            steps.take(*ask);
        }
    }
    steps
}
