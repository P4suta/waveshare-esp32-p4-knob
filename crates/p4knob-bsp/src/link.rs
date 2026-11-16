/// Turns the state of a host port into the changes of the link that the runtime takes.
///
/// The port counts each time its link went down, so a departure and a return between two reads still show as a down and an up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinkWatch {
    /// The state of the link that the runtime took last.
    reported_up: bool,
    /// The count of downs that the reported state includes.
    downs_seen: u32,
    /// A report went astray, so the link has to show a down.
    lost: bool,
}

impl LinkWatch {
    /// Starts with a link that the runtime takes as down.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            reported_up: false,
            downs_seen: 0,
            lost: false,
        }
    }

    /// The next change to report for a port, from its readiness and the times that its link went down.
    ///
    /// Returns `true` for an up, `false` for a down, and `None` while the reported state holds.
    pub fn change(&mut self, ready: bool, downs: u32) -> Option<bool> {
        if self.reported_up && (self.lost || !ready || downs != self.downs_seen) {
            self.reported_up = false;
            self.lost = false;
            self.downs_seen = downs;
            return Some(false);
        }
        if !self.reported_up && ready {
            self.reported_up = true;
            self.lost = false;
            self.downs_seen = downs;
            return Some(true);
        }
        None
    }

    /// Records that the port lost a report, so a link that the runtime takes as up shows a down next.
    pub const fn lose(&mut self) {
        self.lost = self.reported_up;
    }

    /// The state of the link that the runtime took last.
    #[must_use]
    pub const fn up(&self) -> bool {
        self.reported_up
    }

    /// The count of downs that the reported state includes.
    #[must_use]
    pub const fn downs(&self) -> u32 {
        self.downs_seen
    }
}

impl Default for LinkWatch {
    fn default() -> Self {
        Self::new()
    }
}

/// What became of one report that a port queued.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The host hasn't taken the report, and the link holds.
    Pending,
    /// The host took the report.
    Taken,
    /// The link went down or the bus failed the report before the host took it.
    Lost,
}

/// The counters of a port at the time it queued one report.
///
/// The runtime keeps one report in flight, so the next report that the host takes is that one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Delivery {
    taken: u32,
    downs: u32,
    failed: u32,
}

impl Delivery {
    /// Starts a delivery from the counts of taken reports, downs, and failed reports.
    #[must_use]
    pub const fn new(taken: u32, downs: u32, failed: u32) -> Self {
        Self {
            taken,
            downs,
            failed,
        }
    }

    /// The outcome under the present counts of the port.
    #[must_use]
    pub const fn outcome(&self, taken: u32, downs: u32, failed: u32) -> Outcome {
        if taken != self.taken {
            Outcome::Taken
        } else if downs != self.downs || failed != self.failed {
            Outcome::Lost
        } else {
            Outcome::Pending
        }
    }
}
