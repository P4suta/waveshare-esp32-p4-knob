//! The decisions of `knobctl daemon`: which slot the frontmost app takes, when the volume and the gauges go out, and which command a host action runs.

use host_link::message::{Offset, Slot};
use serde::Deserialize;
use std::{collections::BTreeMap, fmt, num::NonZeroU32, time::Duration};

/// The seconds between two sets of gauges of a configuration that names none.
const GAUGE_INTERVAL_S: u64 = 2;
/// The longest interval between two sets of gauges, an hour.
const LONGEST_GAUGE_INTERVAL_S: u64 = 60 * 60;

const fn default_gauge_interval_s() -> u64 {
    GAUGE_INTERVAL_S
}

/// The configuration of the daemon.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub default_slot: u8,
    /// The slot of each app by its bundle identifier.
    #[serde(default)]
    pub apps: BTreeMap<String, u8>,
    /// The words of the command line of each host action number.
    #[serde(default)]
    pub actions: BTreeMap<String, Vec<String>>,
    /// The seconds between two sets of gauges of the load of the Mac, from 1 to 3,600.
    #[serde(default = "default_gauge_interval_s")]
    pub gauge_interval_s: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            default_slot: 0,
            apps: BTreeMap::new(),
            actions: BTreeMap::new(),
            gauge_interval_s: GAUGE_INTERVAL_S,
        }
    }
}

/// Why a text holds no configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigFault {
    Syntax(String),
    /// A slot outside the slots of the device.
    Slot(u8),
    /// A host action key without a number.
    Action(String),
    /// A host action without a command.
    Command(String),
    /// An interval of the gauges outside 1 to 3,600 seconds.
    Interval(u64),
}

impl fmt::Display for ConfigFault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax(message) => write!(formatter, "the text is no configuration: {message}"),
            Self::Slot(slot) => write!(formatter, "slot {slot} is outside the slots of the device"),
            Self::Action(key) => write!(formatter, "host action {key:?} is no number"),
            Self::Command(key) => write!(formatter, "host action {key} names no command"),
            Self::Interval(seconds) => write!(
                formatter,
                "the gauges take an interval from 1 to {LONGEST_GAUGE_INTERVAL_S} seconds, not {seconds}"
            ),
        }
    }
}

impl std::error::Error for ConfigFault {}

/// Reads a configuration.
///
/// # Errors
///
/// Returns a fault for a text that isn't a configuration, a slot outside the device, and a faulty host action.
pub fn config(text: &str) -> Result<Config, ConfigFault> {
    let config: Config =
        toml::from_str(text).map_err(|error| ConfigFault::Syntax(error.message().to_owned()))?;
    for slot in config.apps.values().chain([&config.default_slot]) {
        if *slot >= Slot::COUNT {
            return Err(ConfigFault::Slot(*slot));
        }
    }
    for (key, command) in &config.actions {
        if key.parse::<u16>().is_err() {
            return Err(ConfigFault::Action(key.clone()));
        }
        if command.first().is_none_or(String::is_empty) {
            return Err(ConfigFault::Command(key.clone()));
        }
    }
    if !(1..=LONGEST_GAUGE_INTERVAL_S).contains(&config.gauge_interval_s) {
        return Err(ConfigFault::Interval(config.gauge_interval_s));
    }
    Ok(config)
}

/// The load of the Mac as two percentages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Load {
    /// The load average of the last minute for each logical processor, held at 100.
    pub processor: u8,
    /// The memory that apps, the kernel, and the compressor take of the whole memory.
    pub memory: u8,
}

/// What the daemon saw at one look.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Look {
    /// The bundle identifier of the frontmost app, or none when no tool names it.
    pub app: Option<String>,
    /// The output volume from 0 to 100 and whether the Mac silences its output, or none without a volume.
    pub volume: Option<(u8, bool)>,
    /// The seconds since the Unix epoch and the local offset, or none without a readable offset.
    pub time: Option<(u64, Offset)>,
    /// The load of the Mac, or none when the daemon read none at this look.
    pub load: Option<Load>,
    /// The time of the look on a clock that never moves back, since the daemon started.
    pub at: Duration,
}

/// What the daemon does after a look or a host action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Deed {
    Select(u8),
    Volume {
        percent: u8,
        muted: bool,
    },
    /// Runs the words of a command line without a shell.
    Run(Vec<String>),
    /// Sets the clock of the device.
    Time {
        seconds: u64,
        offset: Offset,
    },
    /// Shows the load of the Mac as gauges on the device.
    Gauges(Load),
}

/// The state of the daemon between two looks.
#[derive(Debug, Clone)]
pub struct Daemon {
    config: Config,
    slot: Option<u8>,
    volume: Option<(u8, bool)>,
    /// The slots that hold a profile, as the last welcome named them and the refusals since then left them.
    filled: [bool; Slot::COUNT as usize],
    /// The time that the daemon sent last since the device greeted.
    clock: Option<(u64, Offset)>,
    /// The time of the look whose gauges went out last since the device greeted.
    gauges_at: Option<Duration>,
}

impl Daemon {
    #[must_use]
    pub const fn new(config: Config) -> Self {
        Self {
            config,
            slot: None,
            volume: None,
            filled: [true; Slot::COUNT as usize],
            clock: None,
            gauges_at: None,
        }
    }

    /// Whether a look at an instant has to read the load of the Mac for the gauges.
    ///
    /// The first look after a greeting reads it, and then the first look once the interval of the configuration passed.
    #[must_use]
    pub fn wants_load(&self, at: Duration) -> bool {
        let interval = Duration::from_secs(self.config.gauge_interval_s);
        self.gauges_at
            .is_none_or(|sent| at.saturating_sub(sent) >= interval)
    }

    /// How long the clock of the device runs on one time before the daemon sends another.
    const CLOCK_PERIOD_S: u64 = 60 * 60;

    /// Decides the deeds of one look.
    ///
    /// An app without a slot and an unknown frontmost app take the default slot.
    pub fn look(&mut self, look: &Look) -> Vec<Deed> {
        let mut deeds = Vec::new();
        let holds = |slot: &u8| {
            self.filled
                .get(usize::from(*slot))
                .copied()
                .unwrap_or(false)
        };
        let slot = look
            .app
            .as_ref()
            .and_then(|app| self.config.apps.get(app).copied())
            .filter(holds)
            .or(Some(self.config.default_slot).filter(holds))
            .unwrap_or(0);
        if self.slot != Some(slot) {
            self.slot = Some(slot);
            deeds.push(Deed::Select(slot));
        }
        if let Some((percent, muted)) = look.volume
            && self.volume != look.volume
        {
            self.volume = look.volume;
            deeds.push(Deed::Volume { percent, muted });
        }
        if let Some((seconds, offset)) = look.time
            && self.clock.is_none_or(|(sent, sent_offset)| {
                sent_offset != offset
                    || seconds < sent
                    || seconds.saturating_sub(sent) >= Self::CLOCK_PERIOD_S
            })
        {
            self.clock = look.time;
            deeds.push(Deed::Time { seconds, offset });
        }
        if let Some(load) = look.load
            && self.wants_load(look.at)
        {
            self.gauges_at = Some(look.at);
            deeds.push(Deed::Gauges(load));
        }
        deeds
    }

    /// The command that the configuration maps to a host action number.
    #[must_use]
    pub fn action(&self, id: u16) -> Option<Deed> {
        self.config
            .actions
            .get(&id.to_string())
            .map(|words| Deed::Run(words.clone()))
    }

    /// Takes the active slot and the filled slots that a welcome names, so the daemon selects only another slot.
    pub fn connected(&mut self, welcome: &crate::client::Welcome) {
        self.slot = Some(welcome.active);
        self.filled = welcome.filled;
    }

    /// Notes that the device refused a slot, so the next look falls back to the default slot.
    pub fn refused(&mut self, slot: u8) {
        if let Some(full) = self.filled.get_mut(usize::from(slot)) {
            *full = false;
        }
        self.slot = None;
    }

    /// Forgets what the device knew once the device starts again or opens its channel again.
    pub const fn forget(&mut self) {
        self.slot = None;
        self.volume = None;
        self.clock = None;
        self.gauges_at = None;
    }
}

/// A decimal number of the form `21.29` in hundredths, which drops digits past the second one after the point.
fn hundredths(text: &str) -> Option<u32> {
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    let digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
    if whole.is_empty() || !digits(whole) || !digits(fraction) {
        return None;
    }
    let mut cents = 0;
    for (place, scale) in fraction.bytes().zip([10, 1]) {
        cents += u32::from(place - b'0') * scale;
    }
    whole
        .parse::<u32>()
        .ok()?
        .checked_mul(100)?
        .checked_add(cents)
}

/// The load average of the last minute in hundredths that `sysctl -n vm.loadavg` prints first between braces.
#[must_use]
pub fn load_average(printed: &str) -> Option<u32> {
    let inside = printed.trim().strip_prefix('{')?.strip_suffix('}')?;
    hundredths(inside.split_whitespace().next()?)
}

/// The count that `sysctl -n hw.logicalcpu` prints, which has to be one or more.
#[must_use]
pub fn processors(printed: &str) -> Option<NonZeroU32> {
    printed.trim().parse().ok()
}

/// The bytes of memory that `sysctl -n hw.memsize` prints.
#[must_use]
pub fn memory_size(printed: &str) -> Option<u64> {
    printed.trim().parse().ok()
}

/// The pages that `vm_stat` counts as taken, with the size of a page from its first line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TakenPages {
    /// The bytes of one page.
    pub page_size: u64,
    /// The pages in use that can leave memory, as `Pages active` counts them.
    pub active: u64,
    /// The pages that can't leave memory, as `Pages wired down` counts them.
    pub wired: u64,
    /// The pages that the in-memory compressor takes, as `Pages occupied by compressor` counts them.
    pub compressor: u64,
}

/// The taken pages that `vm_stat` prints, or none when a count or the size of a page is missing.
///
/// Its first line names the size of a page, and each later line names a count with a period after it.
#[must_use]
pub fn taken_pages(printed: &str) -> Option<TakenPages> {
    let page_size = printed
        .lines()
        .next()?
        .split_once("(page size of ")?
        .1
        .strip_suffix(" bytes)")?
        .parse()
        .ok()?;
    let count = |name: &str| {
        printed.lines().find_map(|line| {
            line.strip_prefix(name)?
                .strip_prefix(':')?
                .trim()
                .strip_suffix('.')?
                .parse()
                .ok()
        })
    };
    Some(TakenPages {
        page_size,
        active: count("Pages active")?,
        wired: count("Pages wired down")?,
        compressor: count("Pages occupied by compressor")?,
    })
}

/// The load average of the last minute for each logical processor as a percentage, held at 100.
#[must_use]
pub const fn processor_load(hundredths: u32, processors: NonZeroU32) -> u8 {
    let share = hundredths / processors.get();
    if share > 100 { 100 } else { share as u8 }
}

/// The share of the memory that the taken pages fill as a percentage, rounded down and held at 100, or none without memory.
#[must_use]
pub const fn memory_use(pages: TakenPages, memory: u64) -> Option<u8> {
    let taken = pages
        .active
        .saturating_add(pages.wired)
        .saturating_add(pages.compressor)
        .saturating_mul(pages.page_size);
    match (taken as u128 * 100).checked_div(memory as u128) {
        Some(share) if share > 100 => Some(100),
        Some(share) => Some(share as u8),
        None => None,
    }
}

/// The local offset that `date +%z` prints as a sign, two digits of hours, and two digits of minutes.
#[must_use]
pub fn utc_offset(printed: &str) -> Option<Offset> {
    let text = printed.trim();
    let (sign, digits) = match text.strip_prefix('+') {
        Some(rest) => (1, rest),
        None => (-1, text.strip_prefix('-')?),
    };
    if digits.len() != 4 || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let hours: i16 = digits.get(..2)?.parse().ok()?;
    let minutes: i16 = digits.get(2..)?.parse().ok()?;
    if minutes >= 60 {
        return None;
    }
    Offset::new(sign * (hours * 60 + minutes))
}

/// The serial number of the frontmost app that `lsappinfo front` prints.
#[must_use]
pub fn front_asn(printed: &str) -> Option<&str> {
    Some(printed.trim()).filter(|asn| asn.starts_with("ASN:"))
}

/// The bundle identifier that `lsappinfo info -only bundleid` prints on a line of its own as `bundleID="..."`.
#[must_use]
pub fn front_app(printed: &str) -> Option<String> {
    printed.lines().find_map(|line| {
        line.trim()
            .strip_prefix("bundleID=\"")
            .and_then(|rest| rest.strip_suffix('"'))
            .filter(|app| !app.is_empty())
            .map(str::to_owned)
    })
}

/// The output volume and the silenced output that `osascript -e "get volume settings"` prints.
#[must_use]
pub fn volume_settings(printed: &str) -> Option<(u8, bool)> {
    let field = |name: &str| {
        printed
            .trim()
            .split(", ")
            .find_map(|part| part.strip_prefix(name))
    };
    let percent = field("output volume:")?.parse::<u8>().ok()?;
    let muted = match field("output muted:")? {
        "true" => true,
        "false" => false,
        _ => return None,
    };
    Some((percent.min(100), muted))
}
