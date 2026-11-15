//! The bus exchanges and the report layout of a CST9217 capacitive controller.
//!
//! The exchanges follow the publisher's driver, and the tests compare them with its recorded trace.
#![no_std]

/// One step on the reset line of the controller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResetStep {
    /// Holds the controller in reset or lets it run.
    Line { asserted: bool },
    /// Waits before the next step.
    Wait { ms: u16 },
}

/// One step on the bus of the controller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Waits before the next step.
    Wait { ms: u16 },
    /// Writes two bytes in one bus transfer.
    Write([u8; 2]),
    /// Reads this many bytes in one bus transfer.
    Read { length: u8 },
}

const COMMAND_MODE: [u8; 2] = [0xD1, 0x01];
const CHECK_CODE: [u8; 2] = [0xD1, 0xFC];
const RESOLUTION: [u8; 2] = [0xD1, 0xF8];
const PROJECT: [u8; 2] = [0xD2, 0x04];
const REPORT: [u8; 2] = [0xD0, 0x00];
/// The pause between the write that selects a register and the transfer that follows.
const SELECT_MS: u16 = 2;
const ANSWER_BYTES: u8 = 4;
const ACKNOWLEDGE: u8 = 0xAB;
const CONTACT_STATUS: u8 = 0x06;

/// The steps that reset the controller through its reset line.
pub const RESET: [ResetStep; 4] = [
    ResetStep::Line { asserted: true },
    ResetStep::Wait { ms: 10 },
    ResetStep::Line { asserted: false },
    ResetStep::Wait { ms: 50 },
];

/// The steps that put the controller in command mode after a reset and read three answers about it.
///
/// The publisher's driver never leaves command mode before it reads reports.
pub const START: [Step; 13] = [
    Step::Write(COMMAND_MODE),
    Step::Wait { ms: SELECT_MS },
    Step::Write(COMMAND_MODE),
    Step::Wait { ms: 10 },
    Step::Write(CHECK_CODE),
    Step::Wait { ms: SELECT_MS },
    Step::Read {
        length: ANSWER_BYTES,
    },
    Step::Write(RESOLUTION),
    Step::Wait { ms: SELECT_MS },
    Step::Read {
        length: ANSWER_BYTES,
    },
    Step::Write(PROJECT),
    Step::Wait { ms: SELECT_MS },
    Step::Read {
        length: ANSWER_BYTES,
    },
];

/// The number of bytes in one report.
pub const REPORT_BYTES: usize = 10;

/// The steps that read one report.
pub const REPORT_EXCHANGE: [Step; 3] = [
    Step::Write(REPORT),
    Step::Wait { ms: SELECT_MS },
    Step::Read {
        length: REPORT_BYTES as u8,
    },
];

/// How often the publisher's driver tries one exchange before it resets the controller.
pub const ATTEMPTS: u8 = 5;

/// How long the publisher's driver waits after a failed transfer before the next attempt.
pub const RETRY_WAIT_MS: u16 = 3;

/// What one report says about the panel surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Report {
    /// A finger rests at this position, in the controller's own axes.
    Contact { x: u16, y: u16 },
    /// No finger rests on the surface.
    Released,
}

/// Why ten bytes say nothing about the panel surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportFault {
    /// The acknowledge byte holds this value in place of the expected one.
    Acknowledge(u8),
}

/// Reads one report.
///
/// # Errors
///
/// Returns a fault when the bytes aren't a report, which says nothing about a contact or its release.
pub const fn report(bytes: &[u8; REPORT_BYTES]) -> Result<Report, ReportFault> {
    if bytes[6] != ACKNOWLEDGE {
        return Err(ReportFault::Acknowledge(bytes[6]));
    }
    let contacts = bytes[5] & 0x7F;
    if contacts == 0 || bytes[0] & 0x0F != CONTACT_STATUS {
        return Ok(Report::Released);
    }
    Ok(Report::Contact {
        x: (bytes[1] as u16) << 4 | (bytes[3] >> 4) as u16,
        y: (bytes[2] as u16) << 4 | (bytes[3] & 0x0F) as u16,
    })
}

/// What the controller states about itself in the three answers of the start sequence.
///
/// The publisher's driver writes these values to its log and uses none of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Identity {
    pub check_code: [u8; 4],
    pub width: u16,
    pub height: u16,
    pub project: u16,
    pub chip: u16,
}

impl Identity {
    /// Reads the three answers in the order of the start sequence.
    #[must_use]
    pub const fn read(answers: &[[u8; 4]; 3]) -> Self {
        let [check_code, resolution, project] = *answers;
        Self {
            check_code,
            width: u16::from_le_bytes([resolution[0], resolution[1]]),
            height: u16::from_le_bytes([resolution[2], resolution[3]]),
            project: u16::from_le_bytes([project[0], project[1]]),
            chip: u16::from_le_bytes([project[2], project[3]]),
        }
    }
}
