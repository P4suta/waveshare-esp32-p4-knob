use xtask::{
    private_copies::{COPY_FIELDS, CopyFault, PrivateCopies, SharedSource},
    sources::Inventory,
};

const DIGEST: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
const ROOT: &str = "~/Archive/board/sources";
const HEADER: &str = "[archive]\nroot = \"~/Archive/board/sources\"\n\n";
const SNAPSHOT: &str =
    "https://web.archive.org/web/20260101000000/https://example.com/datasheet.pdf";

const COMPLETE: [(&str, &str); 10] = [
    ("url", "https://example.com/datasheet.pdf"),
    ("title", "Clock data sheet"),
    ("publisher", "Example Semiconductors"),
    ("retrieved", "2026-11-20"),
    ("model", "PCF85063A"),
    ("revision", "Revision 7.3"),
    ("license", "Copyright with no reuse license stated"),
    ("unverified", "Which variant the delivered unit carries"),
    (
        "private_path",
        "~/Archive/board/sources/clock-datasheet/datasheet.pdf",
    ),
    ("sha256", DIGEST),
];

fn record(fields: &[(&str, &str)]) -> String {
    let mut text = String::from("[[copy]]\n");
    for (key, value) in fields {
        text.push_str(&format!("{key} = \"{value}\"\n"));
    }
    text
}

fn changed(changes: &[(&str, &'static str)]) -> String {
    let fields: Vec<_> = COMPLETE
        .iter()
        .map(|(key, old)| {
            let new = changes
                .iter()
                .find(|(field, _)| field == key)
                .map(|(_, value)| *value);
            (*key, new.unwrap_or(*old))
        })
        .collect();
    record(&fields)
}

fn replaced(field: &str, value: &'static str) -> String {
    changed(&[(field, value)])
}

fn manifest(records: &[String]) -> String {
    format!("{HEADER}{}", records.concat())
}

#[test]
fn a_complete_record_is_accepted() -> Result<(), CopyFault> {
    let copies = PrivateCopies::parse(&manifest(&[record(&COMPLETE)]))?;
    assert_eq!(copies.root(), ROOT);
    assert_eq!(copies.copies().len(), 1);
    let copy = &copies.copies()[0];
    assert_eq!(copy.url(), "https://example.com/datasheet.pdf");
    assert_eq!(
        copy.private_path(),
        "~/Archive/board/sources/clock-datasheet/datasheet.pdf"
    );
    assert_eq!(copy.sha256(), DIGEST);
    assert_eq!(copy.snapshot(), None);
    Ok(())
}

#[test]
fn a_record_without_a_digest_is_rejected() {
    let fields: Vec<_> = COMPLETE
        .iter()
        .copied()
        .filter(|(key, _)| *key != "sha256")
        .collect();
    assert_eq!(
        PrivateCopies::parse(&manifest(&[record(&fields)])).err(),
        Some(CopyFault::MissingField {
            record: 0,
            field: "sha256"
        })
    );
}

#[test]
fn each_required_field_is_enforced_while_the_others_hold() {
    for field in COPY_FIELDS {
        let absent: Vec<_> = COMPLETE
            .iter()
            .copied()
            .filter(|(key, _)| *key != field)
            .collect();
        assert_eq!(
            PrivateCopies::parse(&manifest(&[record(&absent)])).err(),
            Some(CopyFault::MissingField { record: 0, field }),
            "{field} absent"
        );
        assert_eq!(
            PrivateCopies::parse(&manifest(&[replaced(field, "")])).err(),
            Some(CopyFault::MissingField { record: 0, field }),
            "{field} empty"
        );
    }
}

#[test]
fn a_later_incomplete_record_is_reported_by_its_position() {
    let incomplete = record(&COMPLETE[1..]);
    let second = changed(&[
        ("url", "https://example.com/other.pdf"),
        (
            "private_path",
            "~/Archive/board/sources/other-datasheet/other.pdf",
        ),
    ]);
    assert_eq!(
        PrivateCopies::parse(&manifest(&[record(&COMPLETE), second, incomplete])).err(),
        Some(CopyFault::MissingField {
            record: 2,
            field: "url"
        })
    );
}

#[test]
fn a_digest_is_sixty_four_lowercase_hexadecimal_digits() {
    let uppercase = DIGEST.to_uppercase();
    let long = format!("{DIGEST}0");
    for digest in [uppercase.as_str(), &DIGEST[1..], long.as_str(), "digest"] {
        let fields: Vec<_> = COMPLETE
            .iter()
            .map(|(key, value)| (*key, if *key == "sha256" { digest } else { *value }))
            .collect();
        assert_eq!(
            PrivateCopies::parse(&manifest(&[record(&fields)])).err(),
            Some(CopyFault::MalformedDigest { record: 0 }),
            "{digest}"
        );
    }
}

#[test]
fn a_private_path_names_one_file_in_its_own_directory_below_the_root() {
    for path in [
        "~/Archive/board/sources/datasheet.pdf",
        "~/Archive/board/sources/clock/extra/datasheet.pdf",
        "~/Archive/board/sources/clock/",
        "~/Archive/board/sources//datasheet.pdf",
        "~/Archive/board/sources/../datasheet.pdf",
        "~/Archive/board/sources/clock/..",
        "~/Archive/board/sources/./datasheet.pdf",
        "~/Archive/board/other/clock/datasheet.pdf",
        "~/Archive/board/sourcesx/clock/datasheet.pdf",
        "/Users/someone/Archive/board/sources/clock/datasheet.pdf",
        "~/Archive/board/sources/clock\\\\datasheet.pdf",
    ] {
        let text = manifest(&[replaced("private_path", path)]);
        assert_eq!(
            PrivateCopies::parse(&text).err(),
            Some(CopyFault::PathOutsideRoot { record: 0 }),
            "{path}"
        );
    }
}

#[test]
fn two_records_cannot_share_one_directory() {
    let other_file = record(&[
        ("url", "https://example.com/other.pdf"),
        ("title", "Other data sheet"),
        ("publisher", "Example Semiconductors"),
        ("retrieved", "2026-11-20"),
        ("model", "PCF85063TP"),
        ("revision", "Revision 4"),
        ("license", "Copyright with no reuse license stated"),
        ("unverified", "Which variant the delivered unit carries"),
        (
            "private_path",
            "~/Archive/board/sources/clock-datasheet/other.pdf",
        ),
        ("sha256", DIGEST),
    ]);
    assert_eq!(
        PrivateCopies::parse(&manifest(&[record(&COMPLETE), other_file])).err(),
        Some(CopyFault::SharedDirectory { record: 1 })
    );
}

#[test]
fn two_records_cannot_name_one_address() {
    let other_directory = replaced(
        "private_path",
        "~/Archive/board/sources/clock-copy/datasheet.pdf",
    );
    assert_eq!(
        PrivateCopies::parse(&manifest(&[record(&COMPLETE), other_directory])).err(),
        Some(CopyFault::DuplicateAddress { record: 1 })
    );
}

#[test]
fn an_address_uses_https() {
    for url in [
        "http://example.com/datasheet.pdf",
        "example.com/datasheet.pdf",
    ] {
        let fields: Vec<_> = COMPLETE
            .iter()
            .map(|(key, value)| (*key, if *key == "url" { url } else { *value }))
            .collect();
        assert_eq!(
            PrivateCopies::parse(&manifest(&[record(&fields)])).err(),
            Some(CopyFault::InsecureAddress { record: 0 }),
            "{url}"
        );
    }
}

#[test]
fn a_snapshot_names_an_existing_internet_archive_capture() -> Result<(), CopyFault> {
    let mut fields = COMPLETE.to_vec();
    fields.push(("snapshot", SNAPSHOT));
    let copies = PrivateCopies::parse(&manifest(&[record(&fields)]))?;
    assert_eq!(copies.copies()[0].snapshot(), Some(SNAPSHOT));
    for snapshot in [
        "",
        "https://example.com/datasheet.pdf",
        "http://web.archive.org/web/20260101000000/https://example.com/datasheet.pdf",
        "https://web.archive.org/web/2026/https://example.com/datasheet.pdf",
        "https://web.archive.org/web/20260101000000/",
        "https://web.archive.org/web/2026010100000x/https://example.com/datasheet.pdf",
    ] {
        let mut fields = COMPLETE.to_vec();
        fields.push(("snapshot", snapshot));
        assert_eq!(
            PrivateCopies::parse(&manifest(&[record(&fields)])).err(),
            Some(CopyFault::MalformedSnapshot { record: 0 }),
            "{snapshot}"
        );
    }
    Ok(())
}

#[test]
fn the_root_lies_below_the_home_directory_without_traversal() {
    let body = record(&COMPLETE);
    assert_eq!(
        PrivateCopies::parse(&body).err(),
        Some(CopyFault::MissingRoot)
    );
    for root in [
        "/Users/someone/Archive/board/sources",
        "Archive/board/sources",
        "~/",
        "~/Archive/../sources",
        "~/Archive//sources",
        "~/Archive/board/sources/",
    ] {
        let text = format!("[archive]\nroot = \"{root}\"\n\n{body}");
        assert_eq!(
            PrivateCopies::parse(&text).err(),
            Some(CopyFault::RootOutsideHome),
            "{root}"
        );
    }
}

#[test]
fn a_manifest_without_copies_or_with_invalid_syntax_is_rejected() {
    assert_eq!(
        PrivateCopies::parse(HEADER).err(),
        Some(CopyFault::NoCopies)
    );
    assert_eq!(
        PrivateCopies::parse(&format!("{HEADER}copy = []\n")).err(),
        Some(CopyFault::NoCopies)
    );
    assert!(matches!(
        PrivateCopies::parse(&format!("{HEADER}[[copy]\n")),
        Err(CopyFault::Syntax(_))
    ));
}

fn inventory_of(url: &str) -> Result<Inventory, String> {
    Inventory::parse(&format!(
        "[[source]]\nurl = \"{url}\"\nretrieved = \"2026-11-20\"\nmodel = \"Board\"\nrevision = \"commit 1\"\nlicense = \"Apache-2.0\"\nunverified = \"Nothing\"\n"
    ))
    .map_err(|fault| fault.to_string())
}

#[test]
fn a_source_is_described_in_the_inventory_or_the_manifest_alone() -> Result<(), String> {
    let copies =
        PrivateCopies::parse(&manifest(&[record(&COMPLETE)])).map_err(|fault| fault.to_string())?;
    assert_eq!(
        copies.check_apart(&inventory_of("https://example.com/board.h")?),
        Ok(())
    );
    assert_eq!(
        copies.check_apart(&inventory_of("https://example.com/datasheet.pdf")?),
        Err(SharedSource {
            url: "https://example.com/datasheet.pdf".to_owned()
        })
    );
    Ok(())
}
