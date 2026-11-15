use std::fmt;

pub const SECTIONS: [&str; 6] = [
    "Status",
    "Context",
    "Decision",
    "Alternatives",
    "Consequences",
    "Confirmation",
];
const FRONT_MATTER_FENCE: &str = "---";
const DATE_PARTS: [(usize, u32, u32); 3] = [(4, 0, 9999), (2, 1, 12), (2, 1, 31)];

#[derive(Debug, PartialEq, Eq)]
pub enum RecordFault {
    MissingFrontMatter,
    MissingDate,
    MalformedDate,
    MissingTitle,
    MissingSection(&'static str),
    EmptySection(&'static str),
    UnknownSection(String),
}

impl fmt::Display for RecordFault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingFrontMatter => {
                formatter.write_str("start with front matter between --- lines")
            }
            Self::MissingDate => {
                formatter.write_str("name the decision date as `date: YYYY-MM-DD`")
            }
            Self::MalformedDate => formatter.write_str("write the date as YYYY-MM-DD"),
            Self::MissingTitle => {
                formatter.write_str("follow the front matter with one `# ` title")
            }
            Self::MissingSection(section) => {
                write!(formatter, "add `## {section}` in the required order")
            }
            Self::EmptySection(section) => write!(formatter, "write `## {section}`"),
            Self::UnknownSection(section) => {
                write!(
                    formatter,
                    "remove `## {section}`, which no decision record carries"
                )
            }
        }
    }
}

impl std::error::Error for RecordFault {}

pub fn check(text: &str) -> Result<(), RecordFault> {
    let mut lines = text.lines();
    if lines.next() != Some(FRONT_MATTER_FENCE) {
        return Err(RecordFault::MissingFrontMatter);
    }
    let mut date = None;
    let mut closed = false;
    for line in lines.by_ref() {
        if line == FRONT_MATTER_FENCE {
            closed = true;
            break;
        }
        if let Some(value) = line.strip_prefix("date:") {
            date = Some(value.trim());
        }
    }
    if !closed {
        return Err(RecordFault::MissingFrontMatter);
    }
    if !is_date(date.ok_or(RecordFault::MissingDate)?) {
        return Err(RecordFault::MalformedDate);
    }
    let title = lines.by_ref().find(|line| !line.trim().is_empty());
    if !title
        .and_then(|line| line.strip_prefix("# "))
        .is_some_and(|title| !title.trim().is_empty())
    {
        return Err(RecordFault::MissingTitle);
    }
    let mut sections: Vec<(&str, bool)> = Vec::new();
    for line in lines {
        if let Some(heading) = line.strip_prefix("## ") {
            sections.push((heading.trim(), false));
        } else if let Some((_, written)) = sections.last_mut() {
            *written |= !line.trim().is_empty();
        }
    }
    if let Some((heading, _)) = sections
        .iter()
        .find(|(heading, _)| !SECTIONS.contains(heading))
    {
        return Err(RecordFault::UnknownSection((*heading).to_owned()));
    }
    for (index, expected) in SECTIONS.into_iter().enumerate() {
        if sections.get(index).map(|(heading, _)| *heading) != Some(expected) {
            return Err(RecordFault::MissingSection(expected));
        }
    }
    if let Some((heading, _)) = sections.get(SECTIONS.len()) {
        return Err(RecordFault::UnknownSection((*heading).to_owned()));
    }
    match SECTIONS
        .into_iter()
        .zip(&sections)
        .find(|(_, (_, written))| !written)
    {
        Some((section, _)) => Err(RecordFault::EmptySection(section)),
        None => Ok(()),
    }
}

fn is_date(text: &str) -> bool {
    let mut parts = text.split('-');
    DATE_PARTS.into_iter().all(|(digits, least, greatest)| {
        parts.next().is_some_and(|part| {
            part.len() == digits
                && part.bytes().all(|byte| byte.is_ascii_digit())
                && part
                    .parse::<u32>()
                    .is_ok_and(|value| (least..=greatest).contains(&value))
        })
    }) && parts.next().is_none()
}
