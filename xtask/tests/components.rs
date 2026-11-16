use xtask::components::{CaseFault, passed_cases};

#[test]
fn a_case_program_passes_when_every_line_names_one_passed_case() {
    assert_eq!(
        passed_cases("case a_report_leaves passed\ncase a_down_empties passed\n"),
        Ok(2)
    );
}

#[test]
fn a_case_program_without_cases_or_with_other_lines_fails() {
    assert_eq!(passed_cases(""), Err(CaseFault::NoCases));
    assert_eq!(passed_cases("\n"), Err(CaseFault::NoCases));
    assert_eq!(
        passed_cases("case a passed\ncase a passed\n"),
        Err(CaseFault::Repeated("a".to_owned()))
    );
    assert_eq!(
        passed_cases("case a passed\ncase b failed\n"),
        Err(CaseFault::Unexpected("case b failed".to_owned()))
    );
    assert_eq!(
        passed_cases("case  passed\n"),
        Err(CaseFault::Unexpected("case  passed".to_owned())),
        "a case without a name"
    );
}
