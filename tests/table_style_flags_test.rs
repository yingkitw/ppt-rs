//! End-to-end tests for configurable `<a:tblPr>` style flags
//! (python-pptx `Table.first_row` / `horz_banding` / … parity).

use std::io::{Cursor, Read};

use ppt_rs::core::validate_package_bytes;
use ppt_rs::generator::{SlideContent, TableBuilder, create_pptx_with_content};
use zip::ZipArchive;

fn slide1_xml(bytes: &[u8]) -> String {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    archive
        .by_name("ppt/slides/slide1.xml")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    xml
}

fn table_slide(build: impl FnOnce(TableBuilder) -> TableBuilder) -> SlideContent {
    let table = build(TableBuilder::new(vec![3_000_000, 3_000_000]))
        .add_simple_row(vec!["Item", "Value"])
        .add_simple_row(vec!["A", "1"])
        .build();
    SlideContent::new("Data").table(table)
}

#[test]
fn custom_style_flags_land_in_tbl_pr_and_validate() {
    let bytes = create_pptx_with_content(
        "Flags",
        vec![table_slide(|t| t.first_row(true).horz_banding(false).first_col(true))],
    )
    .unwrap();

    assert!(
        validate_package_bytes(&bytes).is_valid(),
        "custom-flag table deck must pass the zero-repair gate"
    );

    let xml = slide1_xml(&bytes);
    assert!(xml.contains("<a:tblPr firstRow=\"1\" firstCol=\"1\"/>"));
    assert!(!xml.contains("bandRow"));
}

#[test]
fn default_table_keeps_legacy_tbl_pr_bytes() {
    let bytes =
        create_pptx_with_content("Default", vec![table_slide(|t| t)]).unwrap();
    assert!(validate_package_bytes(&bytes).is_valid());

    let xml = slide1_xml(&bytes);
    assert!(xml.contains("<a:tblPr firstRow=\"1\" bandRow=\"1\"/>"));
}

#[test]
fn all_flags_off_emit_empty_tbl_pr_and_validate() {
    let bytes = create_pptx_with_content(
        "Plain",
        vec![table_slide(|t| t.first_row(false).horz_banding(false))],
    )
    .unwrap();
    assert!(validate_package_bytes(&bytes).is_valid());

    let xml = slide1_xml(&bytes);
    assert!(xml.contains("<a:tblPr/>"));
}
