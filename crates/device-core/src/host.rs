//! The dial and the gauges that a program on a host puts on the device.

use crate::binding::Name;

/// A dial that a host shows in place of the view of the layer: a label, two bounds, and a value between them.
///
/// The label follows the rule of a profile name, one to twelve printable ASCII characters.
/// The bounds take any two numbers of 16 bits with the lowest below the highest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dial {
    label: Name,
    lowest: i16,
    highest: i16,
    value: i16,
}

/// Why the core refuses a dial.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialFault {
    /// The label is empty, longer than a profile name, or holds a character outside printable ASCII.
    Label,
    /// The lowest bound reaches the highest one or passes it.
    Bounds,
    /// The value lies outside the bounds.
    Value,
}

impl Dial {
    /// Takes a label, two bounds, and a value.
    ///
    /// # Errors
    ///
    /// Returns the first fault of the label, the bounds, and the value in that order.
    pub fn new(label: &[u8], lowest: i16, highest: i16, value: i16) -> Result<Self, DialFault> {
        let text = core::str::from_utf8(label).map_err(|_| DialFault::Label)?;
        let label = Name::new(text).ok_or(DialFault::Label)?;
        if lowest >= highest {
            return Err(DialFault::Bounds);
        }
        if value < lowest || value > highest {
            return Err(DialFault::Value);
        }
        Ok(Self {
            label,
            lowest,
            highest,
            value,
        })
    }

    #[must_use]
    pub const fn label(&self) -> &Name {
        &self.label
    }

    #[must_use]
    pub const fn lowest(self) -> i16 {
        self.lowest
    }

    #[must_use]
    pub const fn highest(self) -> i16 {
        self.highest
    }

    #[must_use]
    pub const fn value(self) -> i16 {
        self.value
    }

    /// The dial after one detent and whether its value moved.
    ///
    /// A clockwise detent adds one and a counterclockwise detent takes one, and a detent at a bound keeps the value.
    #[must_use]
    pub const fn turned(self, clockwise: bool) -> (Self, bool) {
        let value = if clockwise {
            if self.value < self.highest {
                self.value + 1
            } else {
                self.value
            }
        } else if self.value > self.lowest {
            self.value - 1
        } else {
            self.value
        };
        (Self { value, ..self }, value != self.value)
    }

    /// The dial with a value that a host sets, which takes the nearer bound when it lies outside the bounds.
    #[must_use]
    pub const fn with_value(self, value: i16) -> Self {
        let value = if value < self.lowest {
            self.lowest
        } else if value > self.highest {
            self.highest
        } else {
            value
        };
        Self { value, ..self }
    }

    /// The share of the range up to the value as a whole percentage, rounded down.
    #[must_use]
    pub const fn share(self) -> u8 {
        let range = self.highest as i32 - self.lowest as i32;
        let part = self.value as i32 - self.lowest as i32;
        // The constructor keeps the range positive and the part within it, so the share stays within 100.
        match (part * 100).checked_div(range) {
            Some(share) if share > 100 => 100,
            Some(share) if share > 0 => share as u8,
            Some(_) | None => 0,
        }
    }
}

/// What the device sends the host about the dial after a detent or a press.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialEvent {
    /// A detent turned the dial, which now holds this value.
    Turned { clockwise: bool, value: i16 },
    /// A tap or the `BOOT` key pressed the dial at this value.
    Tapped { value: i16 },
}

/// The label of a gauge: one to eight printable ASCII characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GaugeLabel {
    bytes: [u8; Self::CAPACITY],
    length: u8,
}

impl GaugeLabel {
    pub const CAPACITY: usize = 8;

    /// Accepts between one and eight characters from the space to the tilde.
    #[must_use]
    pub fn new(label: &[u8]) -> Option<Self> {
        if label.is_empty()
            || label.len() > Self::CAPACITY
            || !label.iter().all(|byte| (b' '..=b'~').contains(byte))
        {
            return None;
        }
        let mut bytes = [0; Self::CAPACITY];
        let mut length = 0;
        for (place, byte) in bytes.iter_mut().zip(label) {
            *place = *byte;
            length += 1;
        }
        Some(Self { bytes, length })
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        self.bytes
            .get(..usize::from(self.length))
            .and_then(|bytes| core::str::from_utf8(bytes).ok())
            .unwrap_or("")
    }
}

/// One gauge of a host: a label and a percentage from 0 to 100.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gauge {
    label: GaugeLabel,
    percent: u8,
}

impl Gauge {
    /// The largest percentage of a gauge.
    pub const FULL: u8 = 100;

    #[must_use]
    pub fn new(label: &[u8], percent: u8) -> Option<Self> {
        (percent <= Self::FULL).then_some(())?;
        Some(Self {
            label: GaugeLabel::new(label)?,
            percent,
        })
    }

    #[must_use]
    pub const fn label(&self) -> &GaugeLabel {
        &self.label
    }

    #[must_use]
    pub const fn percent(self) -> u8 {
        self.percent
    }
}

/// The gauges that one host gave, from one to four in their order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gauges {
    list: [Gauge; Self::MOST],
    count: u8,
}

impl Gauges {
    /// The most gauges that a host gives at once.
    pub const MOST: usize = 4;

    /// Takes one to four gauges, and the places after the last one repeat the first.
    #[must_use]
    pub fn new(gauges: &[Gauge]) -> Option<Self> {
        if gauges.len() > Self::MOST {
            return None;
        }
        let first = *gauges.first()?;
        let mut list = [first; Self::MOST];
        let mut count = 0;
        for (place, gauge) in list.iter_mut().zip(gauges) {
            *place = *gauge;
            count += 1;
        }
        Some(Self { list, count })
    }

    #[must_use]
    pub fn as_slice(&self) -> &[Gauge] {
        self.list
            .get(..usize::from(self.count))
            .unwrap_or(&self.list)
    }
}

/// The gauges that the gauges sheet shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostGauges {
    /// No host gave gauges since the start.
    Unset,
    /// The gauges that the host on the serial channel gave last.
    Live(Gauges),
    /// The last gauges of a host that left the serial channel.
    Left(Gauges),
}

impl HostGauges {
    /// The gauges after a host gave new ones, which replace any earlier ones.
    #[must_use]
    pub const fn given(self, gauges: Gauges) -> Self {
        let _replaced = self;
        Self::Live(gauges)
    }

    /// The gauges after the host left the serial channel, which keep their values and carry the mark of the departure.
    #[must_use]
    pub const fn left(self) -> Self {
        match self {
            Self::Live(gauges) | Self::Left(gauges) => Self::Left(gauges),
            Self::Unset => Self::Unset,
        }
    }
}
