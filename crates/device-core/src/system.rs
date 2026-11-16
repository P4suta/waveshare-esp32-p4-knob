use crate::{binding::Profile, settings::Setting};

/// One row of the system list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemRow {
    /// The pages of soft keys that the profile holds.
    Keys,
    /// The settings of the panel.
    Display,
    /// The battery that the power manager states.
    Battery,
    /// The tools that work without a host.
    Tools,
    /// One setting with the values that it offers.
    Setting(Setting),
}

/// The rows that the system list of a profile shows, in their order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SystemRows {
    rows: [SystemRow; Self::MOST],
    count: usize,
}

impl SystemRows {
    /// The most rows that a system list holds.
    pub const MOST: usize = 5;

    /// The rows for a profile in their order.
    ///
    /// The key row comes first when the profile holds a page of soft keys.
    /// The display row, the settings off the display list, the battery row, and the tools row follow.
    #[must_use]
    pub fn of(profile: &Profile) -> Self {
        let keys = (profile.page_count() > 0).then_some(SystemRow::Keys);
        let settings = Setting::ALL
            .into_iter()
            .filter(|setting| !setting.on_display())
            .map(SystemRow::Setting);
        let listed = keys
            .into_iter()
            .chain([SystemRow::Display])
            .chain(settings)
            .chain([SystemRow::Battery, SystemRow::Tools]);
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
        let place = self.position(row)?;
        let next = if forward {
            place.checked_add(1)?
        } else {
            place.checked_sub(1)?
        };
        self.as_slice().get(next).copied()
    }
}
