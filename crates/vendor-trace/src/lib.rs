use std::fmt;

/// Why a trace text can't serve as a record of a driver run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TraceFault {
    /// The text holds no section.
    NoSection,
    /// A line stands before the first section, at this line number from one.
    LineOutsideSection(usize),
    /// Two sections share this name.
    RepeatedSection(String),
    /// This section holds no line.
    EmptySection(String),
    /// The trace lacks this section.
    MissingSection(String),
    /// The trace holds this section where the expected list names another one or none.
    UnexpectedSection(String),
    /// No committed trace exists under this name.
    Absent(String),
    /// The committed trace of this name differs from the generated one, first at this line number from one.
    Drift { name: String, line: usize },
}

impl fmt::Display for TraceFault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSection => formatter.write_str("the trace holds no section"),
            Self::LineOutsideSection(line) => {
                write!(formatter, "line {line} stands before the first section")
            }
            Self::RepeatedSection(name) => write!(formatter, "section [{name}] appears twice"),
            Self::EmptySection(name) => write!(formatter, "section [{name}] holds no line"),
            Self::MissingSection(name) => write!(formatter, "the trace lacks section [{name}]"),
            Self::UnexpectedSection(name) => {
                write!(formatter, "the trace holds section [{name}] out of place")
            }
            Self::Absent(name) => write!(formatter, "no committed trace exists as {name}"),
            Self::Drift { name, line } => write!(
                formatter,
                "the committed trace {name} differs from the generated one at line {line}"
            ),
        }
    }
}

impl std::error::Error for TraceFault {}

/// One named run of a driver with the lines that its stubs recorded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section<'a> {
    pub name: &'a str,
    pub lines: Vec<&'a str>,
}

/// The sections of one trace text in their written order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trace<'a> {
    sections: Vec<Section<'a>>,
}

impl<'a> Trace<'a> {
    /// Splits a trace text into its sections.
    ///
    /// # Errors
    ///
    /// Returns the fault of the first line that breaks the section rules.
    pub fn parse(text: &'a str) -> Result<Self, TraceFault> {
        let mut sections: Vec<Section<'a>> = Vec::new();
        for (index, line) in text.lines().enumerate() {
            let line = line.trim_end();
            if line.is_empty() {
                continue;
            }
            let name = line
                .strip_prefix('[')
                .and_then(|rest| rest.strip_suffix(']'));
            match (name, sections.last_mut()) {
                (Some(name), last) => {
                    if let Some(empty) = last.filter(|section| section.lines.is_empty()) {
                        return Err(TraceFault::EmptySection(empty.name.to_owned()));
                    }
                    if sections.iter().any(|section| section.name == name) {
                        return Err(TraceFault::RepeatedSection(name.to_owned()));
                    }
                    sections.push(Section {
                        name,
                        lines: Vec::new(),
                    });
                }
                (None, Some(section)) => section.lines.push(line),
                (None, None) => return Err(TraceFault::LineOutsideSection(index + 1)),
            }
        }
        match sections.last() {
            None => Err(TraceFault::NoSection),
            Some(last) if last.lines.is_empty() => {
                Err(TraceFault::EmptySection(last.name.to_owned()))
            }
            Some(_) => Ok(Self { sections }),
        }
    }

    #[must_use]
    pub fn sections(&self) -> &[Section<'a>] {
        &self.sections
    }

    /// Returns the lines of one section.
    ///
    /// # Errors
    ///
    /// Returns [`TraceFault::MissingSection`] when the trace lacks the section.
    pub fn section(&self, name: &str) -> Result<&[&'a str], TraceFault> {
        self.sections
            .iter()
            .find(|section| section.name == name)
            .map(|section| section.lines.as_slice())
            .ok_or_else(|| TraceFault::MissingSection(name.to_owned()))
    }

    /// Checks that the trace holds exactly the named sections in the given order.
    ///
    /// # Errors
    ///
    /// Returns the first absent or misplaced section.
    pub fn require(&self, names: &[&str]) -> Result<(), TraceFault> {
        for (index, expected) in names.iter().enumerate() {
            match self.sections.get(index) {
                Some(found) if found.name == *expected => {}
                Some(found) if self.section(expected).is_ok() => {
                    return Err(TraceFault::UnexpectedSection(found.name.to_owned()));
                }
                Some(_) | None => return Err(TraceFault::MissingSection((*expected).to_owned())),
            }
        }
        match self.sections.get(names.len()) {
            Some(surplus) => Err(TraceFault::UnexpectedSection(surplus.name.to_owned())),
            None => Ok(()),
        }
    }
}

/// The sections that the panel driver harness writes.
pub const PANEL_SECTIONS: [&str; 8] = [
    "create",
    "reset",
    "start",
    "start with a failed identity read",
    "start with a failed write",
    "brightness",
    "display on the serial transport",
    "display switch of the driver on the display link",
];

/// The sections that the capacitive controller driver harness writes.
pub const CONTROLLER_SECTIONS: [&str; 12] = [
    "channel",
    "start with a silent bus",
    "start",
    "report with a contact",
    "report with a wrong acknowledge byte after a contact",
    "report with a release",
    "report after one failed write",
    "report after one failed read",
    "report with a silent bus",
    "report with failed reads",
    "decode",
    "stop",
];

/// The sections that the playback codec driver harness writes.
///
/// The harness runs the life of the codec over registers that read as zeros and again over registers that read as ones.
/// The two runs pin the mask of each register update.
pub const PLAYBACK_SECTIONS: [&str; 9] = [
    "channel",
    "open over clear registers",
    "format over clear registers",
    "start over clear registers",
    "stop over clear registers",
    "open over set registers",
    "format over set registers",
    "start over set registers",
    "stop over set registers",
];

/// Compares a generated trace with the committed one of the same name.
///
/// # Errors
///
/// Returns [`TraceFault::Absent`] without a committed trace, and [`TraceFault::Drift`] at the first line that differs.
pub fn compare(name: &str, generated: &str, committed: Option<&str>) -> Result<(), TraceFault> {
    let committed = committed.ok_or_else(|| TraceFault::Absent(name.to_owned()))?;
    if generated == committed {
        return Ok(());
    }
    let mut generated = generated.split_inclusive('\n');
    let mut committed = committed.split_inclusive('\n');
    let mut line = 1;
    while let (Some(ours), Some(theirs)) = (generated.next(), committed.next()) {
        if ours != theirs {
            break;
        }
        line += 1;
    }
    Err(TraceFault::Drift {
        name: name.to_owned(),
        line,
    })
}
