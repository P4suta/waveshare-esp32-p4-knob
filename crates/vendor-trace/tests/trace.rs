use vendor_trace::{Section, Trace, TraceFault, compare};

#[test]
fn a_generated_trace_has_to_equal_the_committed_one() {
    assert_eq!(compare("panel", TEXT, Some(TEXT)), Ok(()));
    assert_eq!(
        compare("panel", TEXT, None),
        Err(TraceFault::Absent("panel".to_owned()))
    );
    assert_eq!(
        compare("panel", TEXT, Some(&TEXT.replace("wait 5", "wait 6"))),
        Err(TraceFault::Drift {
            name: "panel".to_owned(),
            line: 3
        })
    );
    assert_eq!(
        compare("panel", TEXT, Some(&format!("{TEXT}write 3a 55\n"))),
        Err(TraceFault::Drift {
            name: "panel".to_owned(),
            line: 7
        })
    );
    assert_eq!(
        compare("panel", TEXT, Some(TEXT.trim_end_matches("write 36 00\n"))),
        Err(TraceFault::Drift {
            name: "panel".to_owned(),
            line: 6
        })
    );
    assert_eq!(
        compare("panel", TEXT, Some(TEXT.trim_end())),
        Err(TraceFault::Drift {
            name: "panel".to_owned(),
            line: 6
        })
    );
}

const TEXT: &str = "[reset]\npin 29 high\nwait 5\n\n[start]\nwrite 36 00\n";

#[test]
fn a_trace_splits_into_named_sections_in_their_written_order() -> Result<(), TraceFault> {
    let trace = Trace::parse(TEXT)?;
    assert_eq!(
        trace.sections(),
        [
            Section {
                name: "reset",
                lines: Vec::from(["pin 29 high", "wait 5"]),
            },
            Section {
                name: "start",
                lines: Vec::from(["write 36 00"]),
            },
        ]
    );
    assert_eq!(trace.section("start")?, ["write 36 00"]);
    assert_eq!(trace.section("reset")?, ["pin 29 high", "wait 5"]);
    Ok(())
}

#[test]
fn a_section_name_keeps_its_inner_spaces() -> Result<(), TraceFault> {
    let trace = Trace::parse("[start with a silent bus]\nresult fail\n")?;
    assert_eq!(trace.section("start with a silent bus")?, ["result fail"]);
    Ok(())
}

#[test]
fn a_missing_section_is_a_fault() -> Result<(), TraceFault> {
    let trace = Trace::parse(TEXT)?;
    assert_eq!(
        trace.section("brightness"),
        Err(TraceFault::MissingSection("brightness".to_owned()))
    );
    Ok(())
}

#[test]
fn text_that_breaks_the_section_rules_is_rejected() {
    assert_eq!(Trace::parse(""), Err(TraceFault::NoSection));
    assert_eq!(Trace::parse("\n\n"), Err(TraceFault::NoSection));
    assert_eq!(
        Trace::parse("\nwait 5\n[reset]\nwait 5\n"),
        Err(TraceFault::LineOutsideSection(2))
    );
    assert_eq!(
        Trace::parse("[reset]\nwait 5\n[reset]\nwait 5\n"),
        Err(TraceFault::RepeatedSection("reset".to_owned()))
    );
    assert_eq!(
        Trace::parse("[reset]\n[start]\nwait 5\n"),
        Err(TraceFault::EmptySection("reset".to_owned()))
    );
    assert_eq!(
        Trace::parse("[reset]\nwait 5\n[start]\n"),
        Err(TraceFault::EmptySection("start".to_owned()))
    );
}

#[test]
fn a_trace_has_to_hold_exactly_the_required_sections_in_order() -> Result<(), TraceFault> {
    let trace = Trace::parse(TEXT)?;
    assert_eq!(trace.require(&["reset", "start"]), Ok(()));
    assert_eq!(
        trace.require(&["reset", "start", "brightness"]),
        Err(TraceFault::MissingSection("brightness".to_owned()))
    );
    assert_eq!(
        trace.require(&["reset", "brightness", "start"]),
        Err(TraceFault::MissingSection("brightness".to_owned()))
    );
    assert_eq!(
        trace.require(&["reset"]),
        Err(TraceFault::UnexpectedSection("start".to_owned()))
    );
    assert_eq!(
        trace.require(&["start", "reset"]),
        Err(TraceFault::UnexpectedSection("reset".to_owned()))
    );
    Ok(())
}
