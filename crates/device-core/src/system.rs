use crate::{
    binding::Profile, host::HostGauges, link::Transport, settings::Setting, tools::Tool,
    wifi::Station,
};

/// One row of the system list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemRow {
    /// The pages of soft keys that the profile holds.
    Keys,
    /// The settings list.
    Settings,
    /// The tools that work without a host.
    Tools,
    /// The pages about the device.
    Device,
    /// The wireless list, which a board with either radio part offers.
    Wireless,
}

/// Whether a host takes the reports of the device, which the functions that send reports need.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportHost {
    Present,
    Absent,
}

impl ReportHost {
    /// A host takes the reports while a transport carries them.
    #[must_use]
    pub const fn carried_by(carrier: Option<Transport>) -> Self {
        match carrier {
            Some(_) => Self::Present,
            None => Self::Absent,
        }
    }
}

/// The parts of the radio that a board holds, kept apart because a board can hold one without the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Radios {
    /// The board holds the Bluetooth part, so the wireless list offers the row `Bluetooth`.
    pub bluetooth: bool,
    /// The board holds the Wi-Fi part, so the wireless list offers the row `Wi-Fi`.
    pub wifi: bool,
}

impl Radios {
    /// A board without either part.
    pub const NONE: Self = Self {
        bluetooth: false,
        wifi: false,
    };
    /// A board with both parts.
    pub const BOTH: Self = Self {
        bluetooth: true,
        wifi: true,
    };

    /// Whether the board holds either part, so the system list offers the wireless row.
    #[must_use]
    pub const fn any(self) -> bool {
        self.bluetooth || self.wifi
    }
}

/// One row of the wireless list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WirelessRow {
    /// The Bluetooth list.
    Bluetooth,
    /// The page of the Wi-Fi link and of the network time.
    Wifi,
}

impl WirelessRow {
    /// The rows of the wireless list in their order, of which a board shows those of the parts that it holds.
    pub const ALL: [Self; 2] = [Self::Bluetooth, Self::Wifi];
}

/// The rows that the wireless list of a board shows, in their order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WirelessRows {
    rows: [WirelessRow; WirelessRow::ALL.len()],
    count: usize,
}

/// What the device holds that a row needs before its screen shows something.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Holdings {
    /// A host gave gauges since the start, so the tool list offers the row `Gauges`.
    pub gauges: bool,
    /// The store keeps credentials of a network, so the wireless list offers the row `Wi-Fi`.
    pub credentials: bool,
}

impl Holdings {
    /// The holdings that the gauges of a host and the station of the network state.
    #[must_use]
    pub fn of(gauges: HostGauges, station: Station) -> Self {
        Self {
            gauges: gauges != HostGauges::Unset,
            credentials: station != Station::Unset,
        }
    }
}

impl WirelessRows {
    /// The rows of the parts that a board holds, the row `Bluetooth` before the row `Wi-Fi`.
    ///
    /// The row `Wi-Fi` waits for kept credentials, because its page shows the link to their network.
    #[must_use]
    pub fn of(radios: Radios, holdings: Holdings) -> Self {
        let listed = WirelessRow::ALL.into_iter().filter(|row| match row {
            WirelessRow::Bluetooth => radios.bluetooth,
            WirelessRow::Wifi => radios.wifi && holdings.credentials,
        });
        let mut rows = WirelessRow::ALL;
        let mut count = 0;
        for (row, listed) in rows.iter_mut().zip(listed) {
            *row = listed;
            count += 1;
        }
        Self { rows, count }
    }

    #[must_use]
    pub fn as_slice(&self) -> &[WirelessRow] {
        self.rows.get(..self.count).unwrap_or(&self.rows)
    }

    /// The place of a row in the list, from the top.
    #[must_use]
    pub fn position(&self, row: WirelessRow) -> Option<usize> {
        self.as_slice().iter().position(|listed| *listed == row)
    }

    /// The row one place from another, or none past an end of the list.
    #[must_use]
    pub fn beside(&self, row: WirelessRow, forward: bool) -> Option<WirelessRow> {
        beside(self.as_slice(), row, forward)
    }
}

/// One row of the Bluetooth list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BluetoothRow {
    /// One setting with the values that it offers.
    Setting(Setting),
    /// The pairing of a new host in the place of the chosen one.
    Pair,
}

impl BluetoothRow {
    /// The rows of the Bluetooth list in their order.
    pub const ALL: [Self; 2] = [Self::Setting(Setting::RadioHost), Self::Pair];
}

/// One row of the settings list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsRow {
    /// The settings of the panel.
    Display,
    /// One setting with the values that it offers.
    Setting(Setting),
}

impl SettingsRow {
    /// The rows of the settings list in their order: the display group and each setting off the display list.
    pub const ALL: [Self; 3] = [
        Self::Display,
        Self::Setting(Setting::Haptics),
        Self::Setting(Setting::Sound),
    ];
}

/// One row of the device list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceRow {
    /// The battery that the power manager states.
    Battery,
    /// The pages of answers that a device session reads.
    Diagnostics,
    /// The page of the output path of the playback codec and of the sounds.
    Audio,
    /// The page of the input path and of the level of each microphone.
    Microphones,
    /// The page of the start and of the counters of the program.
    Program,
}

impl DeviceRow {
    /// The rows of the device list in their order.
    pub const ALL: [Self; 5] = [
        Self::Battery,
        Self::Diagnostics,
        Self::Audio,
        Self::Microphones,
        Self::Program,
    ];
}

/// One row of the tool list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolRow {
    /// One tool with its view.
    Tool(Tool),
    /// The timers list of the tools that run and pause.
    Timers,
    /// The sheet of the gauges that a host gives.
    Gauges,
}

impl ToolRow {
    /// The rows of the tool list in their order, which keep the list within five rows.
    pub const ALL: [Self; 4] = [
        Self::Tool(Tool::Clock),
        Self::Timers,
        Self::Tool(Tool::Alarm),
        Self::Gauges,
    ];
}

/// The rows that the tool list shows, in their order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToolRows {
    rows: [ToolRow; ToolRow::ALL.len()],
    count: usize,
}

impl ToolRows {
    /// The rows of the tool list, of which the row `Gauges` waits for the gauges of a host.
    #[must_use]
    pub fn of(holdings: Holdings) -> Self {
        let listed = ToolRow::ALL
            .into_iter()
            .filter(|row| *row != ToolRow::Gauges || holdings.gauges);
        let mut rows = ToolRow::ALL;
        let mut count = 0;
        for (row, listed) in rows.iter_mut().zip(listed) {
            *row = listed;
            count += 1;
        }
        Self { rows, count }
    }

    #[must_use]
    pub fn as_slice(&self) -> &[ToolRow] {
        self.rows.get(..self.count).unwrap_or(&self.rows)
    }

    /// The place of a row in the list, from the top.
    #[must_use]
    pub fn position(&self, row: ToolRow) -> Option<usize> {
        self.as_slice().iter().position(|listed| *listed == row)
    }

    /// The row one place from another, or none past an end of the list.
    #[must_use]
    pub fn beside(&self, row: ToolRow, forward: bool) -> Option<ToolRow> {
        beside(self.as_slice(), row, forward)
    }
}

/// The row one place from another in a list, or none past an end of the list.
pub fn beside<T: Copy + PartialEq>(rows: &[T], row: T, forward: bool) -> Option<T> {
    let place = rows.iter().position(|listed| *listed == row)?;
    let next = if forward {
        place.checked_add(1)?
    } else {
        place.checked_sub(1)?
    };
    rows.get(next).copied()
}

/// The rows that the system list of a profile shows, in their order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SystemRows {
    rows: [SystemRow; Self::MOST],
    count: usize,
}

impl SystemRows {
    /// The most rows that a list holds.
    pub const MOST: usize = 5;

    /// The rows for a profile on a board in their order.
    ///
    /// The key row comes first when the profile holds a page of soft keys and a host takes their reports.
    /// The settings row, the tools row, and the device row follow, and the wireless row ends the list of a board with either radio part.
    #[must_use]
    pub fn of(profile: &Profile, radios: Radios, host: ReportHost) -> Self {
        let keys =
            (profile.page_count() > 0 && host == ReportHost::Present).then_some(SystemRow::Keys);
        let wireless = radios.any().then_some(SystemRow::Wireless);
        let listed = keys
            .into_iter()
            .chain([SystemRow::Settings, SystemRow::Tools, SystemRow::Device])
            .chain(wireless);
        let mut rows = [SystemRow::Keys; Self::MOST];
        let mut count = 0;
        for (row, listed) in rows.iter_mut().zip(listed) {
            *row = listed;
            count += 1;
        }
        Self { rows, count }
    }

    #[must_use]
    pub fn as_slice(&self) -> &[SystemRow] {
        self.rows.get(..self.count).unwrap_or(&self.rows)
    }

    /// The place of a row in the list, from the top.
    #[must_use]
    pub fn position(&self, row: SystemRow) -> Option<usize> {
        self.as_slice().iter().position(|listed| *listed == row)
    }

    /// The row one place from another, or none past an end of the list.
    #[must_use]
    pub fn beside(&self, row: SystemRow, forward: bool) -> Option<SystemRow> {
        beside(self.as_slice(), row, forward)
    }
}
