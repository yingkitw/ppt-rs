//! End-to-end tests for per-cell margins
//! (python-pptx `_Cell.margin_left/right/top/bottom` parity).

use std::io::{Cursor, Read};

use ppt_rs::core::validate_package_bytes;
use ppt_rs::generator::{SlideContent, TableBuilder, TableCell, TableRow, create_pptx_with_content};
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

#[test]
fn cell_margins_land_in_tc_pr_and_validate() {
    let table = TableBuilder::new(vec![3_000_000, 3_000_000])
        .add_row(TableRow::new(vec![
            TableCell::new("Item").with_margins(0, 200_000, 100_000, 300_000),
            TableCell::new("Value"),
        ]))
        .add_simple_row(vec!["A", "1"])
        .build();
    let bytes =
        create_pptx_with_content("Margins", vec![SlideContent::new("Data").table(table)]).unwrap();

    assert!(
        validate_package_bytes(&bytes).is_valid(),
        "margins deck must pass the zero-repair gate"
    );

    let xml = slide1_xml(&bytes);
    assert!(xml.contains(
        r#"<a:tcPr marL="0" marR="200000" marT="100000" marB="300000"/>"#
    ));
    // The untouched cell keeps the default (no margin attributes).
    assert_eq!(xml.matches("marL=").count(), 1);
}

#[test]
fn default_cells_emit_no_margin_attributes() {
    let table = TableBuilder::new(vec![3_000_000, 3_000_000])
        .add_simple_row(vec!["Item", "Value"])
        .build();
    let bytes =
        create_pptx_with_content("Default", vec![SlideContent::new("Data").table(table)]).unwrap();
    assert!(validate_package_bytes(&bytes).is_valid());

    let xml = slide1_xml(&bytes);
    assert!(!xml.contains("marL="), "default cells must emit no margins");
}
