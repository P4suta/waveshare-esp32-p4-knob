use xtask::lint_inheritance::{LintFault, missing};

const ROOT: &str = r#"
disallowed-types = [
  { path = "std::sync::Mutex", reason = "Pass owned state through explicit transitions." },
]
disallowed-methods = [
  { path = "std::mem::forget", reason = "Resources must be released through ownership." },
]
"#;

#[test]
fn a_firmware_configuration_that_keeps_every_root_rule_passes() {
    let firmware = r#"
disallowed-types = [
  { path = "std::sync::Mutex", reason = "Pass owned state through explicit transitions." },
]
disallowed-methods = [
  { path = "std::mem::forget", reason = "Resources must be released through ownership." },
  { path = "std::time::Instant::now", reason = "Read the time through the clock rule." },
]
"#;
    assert_eq!(missing(ROOT, firmware), Ok(Vec::new()));
}

#[test]
fn a_firmware_configuration_without_a_root_rule_names_it() {
    let firmware = r#"
disallowed-methods = [
  { path = "std::time::Instant::now", reason = "Read the time through the clock rule." },
]
"#;
    assert_eq!(
        missing(ROOT, firmware),
        Ok([
            "disallowed-types std::sync::Mutex".to_owned(),
            "disallowed-methods std::mem::forget".to_owned(),
        ]
        .to_vec())
    );
}

#[test]
fn a_rule_written_as_a_bare_path_counts_on_either_side() {
    let root = r#"
disallowed-methods = [
  "std::mem::forget",
  { path = "std::boxed::Box::leak", reason = "Resources must not leak." },
]
"#;
    assert_eq!(
        missing(root, r#"disallowed-methods = ["std::boxed::Box::leak"]"#),
        Ok(["disallowed-methods std::mem::forget".to_owned()].to_vec())
    );
    assert_eq!(
        missing(
            root,
            r#"disallowed-methods = ["std::mem::forget", "std::boxed::Box::leak"]"#
        ),
        Ok(Vec::new())
    );
}

#[test]
fn a_configuration_that_isnt_toml_meets_a_refusal() {
    assert_eq!(
        missing(ROOT, "disallowed-methods = ["),
        Err(LintFault::Syntax("firmware"))
    );
    assert_eq!(missing("= broken", ROOT), Err(LintFault::Syntax("root")));
}
