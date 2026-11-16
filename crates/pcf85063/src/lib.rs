//! The register codec of a PCF85063 real-time clock.
//!
//! The clock keeps universal time in its time registers and the local offset in its RAM byte.
//! Both variants of the chip, the PCF85063A and the PCF85063TP, hold the RAM byte at `03h` and the time at `04h` to `0Ah`.
#![no_std]

/// The register that a reading starts from, `Control_1`, which `Control_2`, `Offset`, the RAM byte, and the time follow.
pub const READ_START: u8 = 0x00;
/// The bytes from `Control_1` through the years register.
pub const READ_BYTES: usize = 11;
/// The register that a write starts from, the RAM byte, which the time follows.
pub const WRITE_START: u8 = 0x03;
/// The bytes of one write: the first register, the RAM byte, and the seven time registers.
pub const WRITE_BYTES: usize = 9;

/// The first second of the calendar of the chip, 2000-01-01 00:00:00 in universal time.
pub const FIRST_SECOND: u64 = 946_684_800;
/// The last second of the calendar of the chip, 2099-12-31 23:59:59 in universal time.
pub const LAST_SECOND: u64 = 4_102_444_799;

const DAY_SECONDS: u64 = 24 * 60 * 60;
/// The days of four years of the calendar of the chip, whose first year is a leap year.
const CYCLE_DAYS: u64 = 4 * 365 + 1;
/// 2000-01-01 fell on a Saturday, which the weekday register names 6.
const FIRST_WEEKDAY: u64 = 6;
/// The RAM byte of no offset, which a reading takes as offset 0 plus this bias.
const OFFSET_BIAS: i16 = 0x80;
/// The minutes of one step of the offset in the RAM byte.
const OFFSET_STEP_MINUTES: i16 = 15;
/// The offsets that a host gives, from 12 hours behind to 14 hours ahead, in minutes.
const OFFSET_LIMITS_MINUTES: (i16, i16) = (-12 * 60, 14 * 60);

/// `Control_1` bit 5 stops the clock.
const STOP: u8 = 1 << 5;
/// `Control_1` bit 1 counts the hours from 1 to 12.
const TWELVE_HOURS: u8 = 1 << 1;
/// Seconds bit 7 states that the oscillator stopped since the last write.
const OSCILLATOR_STOPPED: u8 = 1 << 7;

/// The wall time that the clock keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kept {
    /// The seconds since the Unix epoch in universal time.
    pub seconds: u64,
    /// The local offset from universal time in minutes.
    pub offset_minutes: i16,
}

/// Why a reading names no time or a time fits no write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeFault {
    /// `Control_1` stops the clock.
    Stopped,
    /// `Control_1` counts the hours from 1 to 12, so the hours register means another hour.
    TwelveHours,
    /// The oscillator stopped since the last write, so the time is lost.
    OscillatorStopped,
    /// The RAM byte holds no offset of this codec, such as the reset value `00h`.
    NoOffset(u8),
    /// A register holds a value outside its range or a digit past nine.
    Field { register: u8, value: u8 },
    /// The time falls outside the calendar of the chip.
    Calendar(u64),
    /// The offset is no whole quarter hour within the offsets that a host gives.
    Offset(i16),
}

/// Whether the oscillator flag of the seconds register states a stop since the time was last set.
#[must_use]
pub const fn oscillator_stopped(registers: &[u8; READ_BYTES]) -> bool {
    let [_, _, _, _, seconds, ..] = *registers;
    seconds & OSCILLATOR_STOPPED != 0
}

/// The free RAM byte at `03h`, which holds the offset of the kept time.
#[must_use]
pub const fn free_byte(registers: &[u8; READ_BYTES]) -> u8 {
    let [_, _, _, ram, ..] = *registers;
    ram
}

/// The time of the registers from `Control_1` through the years register.
///
/// # Errors
///
/// Returns the first fault of the control registers, the oscillator, the RAM byte, and the time registers, in that order.
pub fn read(registers: &[u8; READ_BYTES]) -> Result<Kept, TimeFault> {
    let [
        control,
        _,
        _,
        ram,
        seconds,
        minutes,
        hours,
        days,
        weekday,
        months,
        years,
    ] = *registers;
    if control & STOP != 0 {
        return Err(TimeFault::Stopped);
    }
    if control & TWELVE_HOURS != 0 {
        return Err(TimeFault::TwelveHours);
    }
    if seconds & OSCILLATOR_STOPPED != 0 {
        return Err(TimeFault::OscillatorStopped);
    }
    let offset_minutes = offset_of(ram)?;
    let field = |register: u8, value: u8, mask: u8, limits: (u8, u8)| {
        decimal(value & mask)
            .filter(|decoded| (limits.0..=limits.1).contains(decoded))
            .ok_or(TimeFault::Field { register, value })
    };
    let second = field(0x04, seconds, 0x7F, (0, 59))?;
    let minute = field(0x05, minutes, 0x7F, (0, 59))?;
    let hour = field(0x06, hours, 0x3F, (0, 23))?;
    let year = field(0x0A, years, 0xFF, (0, 99))?;
    let month = field(0x09, months, 0x1F, (1, 12))?;
    let day = field(0x07, days, 0x3F, (1, month_days(year, month)))?;
    let _weekday = field(0x08, weekday, 0x07, (0, 6))?;
    let day_count = days_before(year, month) + u64::from(day - 1);
    let of_day = u64::from(hour) * 3600 + u64::from(minute) * 60 + u64::from(second);
    Ok(Kept {
        seconds: FIRST_SECOND + day_count * DAY_SECONDS + of_day,
        offset_minutes,
    })
}

/// The bytes that write a time in one access, from the first register through the years register.
///
/// The write clears the flag of a stopped oscillator.
///
/// # Errors
///
/// Returns a fault for a time outside the calendar of the chip or for an offset that the RAM byte can't hold.
pub fn write(kept: Kept) -> Result<[u8; WRITE_BYTES], TimeFault> {
    if !(FIRST_SECOND..=LAST_SECOND).contains(&kept.seconds) {
        return Err(TimeFault::Calendar(kept.seconds));
    }
    let ram = ram_of(kept.offset_minutes)?;
    let since = kept.seconds - FIRST_SECOND;
    let (day_count, of_day) = (since / DAY_SECONDS, since % DAY_SECONDS);
    let (year, month, day) = date_of(day_count);
    let weekday = u8::try_from((day_count + FIRST_WEEKDAY) % 7).unwrap_or(0);
    let unit = |value: u64| u8::try_from(value).unwrap_or(0);
    Ok([
        WRITE_START,
        ram,
        coded(unit(of_day % 60)),
        coded(unit(of_day / 60 % 60)),
        coded(unit(of_day / 3600)),
        coded(day),
        weekday,
        coded(month),
        coded(year),
    ])
}

/// The offset in minutes that a RAM byte of this codec holds.
///
/// The bias puts the reset value `00h` far below the earliest offset, so a byte that no write of this codec set names no offset.
fn offset_of(ram: u8) -> Result<i16, TimeFault> {
    let steps = i16::from(ram) - OFFSET_BIAS;
    let minutes = steps * OFFSET_STEP_MINUTES;
    let (earliest, latest) = OFFSET_LIMITS_MINUTES;
    if minutes < earliest || minutes > latest {
        return Err(TimeFault::NoOffset(ram));
    }
    Ok(minutes)
}

/// The RAM byte of an offset in minutes, which never takes the reset value `00h`.
fn ram_of(minutes: i16) -> Result<u8, TimeFault> {
    let (earliest, latest) = OFFSET_LIMITS_MINUTES;
    if minutes % OFFSET_STEP_MINUTES != 0 || minutes < earliest || minutes > latest {
        return Err(TimeFault::Offset(minutes));
    }
    u8::try_from(minutes / OFFSET_STEP_MINUTES + OFFSET_BIAS)
        .map_err(|_| TimeFault::Offset(minutes))
}

/// The value of two binary-coded decimal digits, or none for a digit past nine.
const fn decimal(byte: u8) -> Option<u8> {
    let (tens, ones) = (byte >> 4, byte & 0x0F);
    if tens > 9 || ones > 9 {
        None
    } else {
        Some(tens * 10 + ones)
    }
}

/// Two binary-coded decimal digits of a value below one hundred.
const fn coded(value: u8) -> u8 {
    ((value / 10) << 4) | (value % 10)
}

/// Whether a year of the calendar of the chip is a leap year, which the chip takes as every year divisible by four.
const fn leap(year: u8) -> bool {
    year.is_multiple_of(4)
}

/// The days of a month of a year of the calendar of the chip.
const fn month_days(year: u8, month: u8) -> u8 {
    match month {
        2 if leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// The days from 2000-01-01 to the first day of a month.
fn days_before(year: u8, month: u8) -> u64 {
    let years = u64::from(year);
    let mut days = years * 365 + years.div_ceil(4);
    for earlier in 1..month {
        days += u64::from(month_days(year, earlier));
    }
    days
}

/// The year, the month, and the day of a count of days from 2000-01-01.
fn date_of(day_count: u64) -> (u8, u8, u8) {
    let cycle = day_count / CYCLE_DAYS;
    let mut left = day_count % CYCLE_DAYS;
    let mut year = cycle * 4;
    for length in [366, 365, 365] {
        if left < length {
            break;
        }
        left -= length;
        year += 1;
    }
    let year = u8::try_from(year).unwrap_or(u8::MAX);
    let mut month = 1;
    while month < 12 && left >= u64::from(month_days(year, month)) {
        left -= u64::from(month_days(year, month));
        month += 1;
    }
    (year, month, u8::try_from(left + 1).unwrap_or(1))
}
