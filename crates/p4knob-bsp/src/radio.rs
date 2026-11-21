//! The steps that a radio thread takes for the orders of its port.

use device_core::{
    radio::{Radio, RadioAsk, RadioEvent},
    settings::RadioHost,
};

/// The most asks that one order leaves: those of a choice and those of a pairing.
const CAPACITY: usize = 6;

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
