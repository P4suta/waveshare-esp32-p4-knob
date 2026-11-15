use xtask::decisions::{RecordFault, SECTIONS, check};

fn record(date: &str, title: &str, sections: &[&str]) -> String {
    let mut text = format!("---\ndate: {date}\n---\n\n{title}\n");
    for section in sections {
        text.push_str(&format!("\n## {section}\n\nA sentence.\n"));
    }
    text
}

#[test]
fn a_complete_record_is_accepted() {
    assert_eq!(
        check(&record("2026-11-15", "# Decide one thing", &SECTIONS)),
        Ok(())
    );
}

#[test]
fn a_record_starts_with_a_dated_front_matter() {
    let body = "# Decide one thing\n\n## Status\n\nProposed.\n";
    assert_eq!(check(body), Err(RecordFault::MissingFrontMatter));
    assert_eq!(
        check(&format!("---\nstatus: proposed\n---\n\n{body}")),
        Err(RecordFault::MissingDate)
    );
    for date in [
        "2026-11-5",
        "2026/11/15",
        "15-11-2026",
        "2026-13-01",
        "2026-00-10",
        "2026-11-32",
        "",
    ] {
        assert_eq!(
            check(&record(date, "# Decide one thing", &SECTIONS)),
            Err(RecordFault::MalformedDate),
            "{date}"
        );
    }
}

#[test]
fn a_record_has_one_title_after_the_front_matter() {
    assert_eq!(
        check(&record("2026-11-15", "Decide one thing", &SECTIONS)),
        Err(RecordFault::MissingTitle)
    );
    assert_eq!(
        check(&record("2026-11-15", "#", &SECTIONS)),
        Err(RecordFault::MissingTitle)
    );
}

#[test]
fn each_section_is_required_while_the_others_hold() {
    for missing in SECTIONS {
        let rest: Vec<_> = SECTIONS
            .iter()
            .copied()
            .filter(|section| *section != missing)
            .collect();
        assert_eq!(
            check(&record("2026-11-15", "# Decide one thing", &rest)),
            Err(RecordFault::MissingSection(missing)),
            "{missing}"
        );
    }
}

#[test]
fn sections_keep_their_order_and_carry_text() {
    let mut swapped = SECTIONS;
    swapped.swap(1, 2);
    assert_eq!(
        check(&record("2026-11-15", "# Decide one thing", &swapped)),
        Err(RecordFault::MissingSection(SECTIONS[1]))
    );
    let empty = "---\ndate: 2026-11-15\n---\n\n# Decide one thing\n\n## Status\n\n## Context\n\nA sentence.\n\n## Decision\n\nA sentence.\n\n## Alternatives\n\nA sentence.\n\n## Consequences\n\nA sentence.\n\n## Confirmation\n\nA sentence.\n";
    assert_eq!(check(empty), Err(RecordFault::EmptySection(SECTIONS[0])));
}

#[test]
fn an_unknown_section_is_rejected() {
    let mut sections = SECTIONS.to_vec();
    sections.push("Progress");
    assert_eq!(
        check(&record("2026-11-15", "# Decide one thing", &sections)),
        Err(RecordFault::UnknownSection("Progress".to_owned()))
    );
}
