//! The registers of an AXP2101 power manager that state the battery.
//!
//! The reading follows the publisher's example, which reads the chip identity, two status registers, and the battery percentage, and writes no register.
#![no_std]

/// The registers that a reading takes, each in its own transfer, in the order of the publisher's example.
pub const REGISTERS: [u8; 4] = [IDENTITY, STATUS_1, STATUS_2, PERCENT];

const IDENTITY: u8 = 0x03;
const STATUS_1: u8 = 0x00;
const STATUS_2: u8 = 0x01;
const PERCENT: u8 = 0xA4;
/// The identities that the publisher's example takes as an AXP2101.
const IDENTITIES: [u8; 2] = [0x47, 0x4A];
/// Status 1 bit 3 states a connected battery.
const BATTERY_CONNECTED: u8 = 1 << 3;
/// The largest percentage that the example takes.
const FULL: u8 = 100;

/// What the charger does, from the charge mode and the charger status of status 2.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Charge {
    /// Charge mode 1.
    Charging,
    /// Charger status 4 outside both modes, which the example names done.
    Charged,
    /// Charge mode 2, so the battery runs the device.
    Discharging,
    /// Every other mode, which the example names standby or not charging.
    Idle,
}

/// What the power manager states about the battery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reading {
    /// Status 1 states no connected battery.
    Absent,
    Present {
        percent: u8,
        charge: Charge,
    },
}

/// Why the register values name no reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerFault {
    /// The identity register names another chip.
    Identity(u8),
    /// The percentage register holds a value past 100.
    Percent(u8),
}

/// The reading of the register values in the order of [`REGISTERS`].
///
/// # Errors
///
/// Returns a fault for an identity of another chip and for a percentage past 100 with a connected battery.
pub fn read(values: [u8; REGISTERS.len()]) -> Result<Reading, PowerFault> {
    let [identity, status_1, status_2, percent] = values;
    if !IDENTITIES.contains(&identity) {
        return Err(PowerFault::Identity(identity));
    }
    if status_1 & BATTERY_CONNECTED == 0 {
        return Ok(Reading::Absent);
    }
    if percent > FULL {
        return Err(PowerFault::Percent(percent));
    }
    let charge = match ((status_2 >> 5) & 0x07, status_2 & 0x07) {
        (1, _) => Charge::Charging,
        (2, _) => Charge::Discharging,
        (_, 4) => Charge::Charged,
        _ => Charge::Idle,
    };
    Ok(Reading::Present { percent, charge })
}
