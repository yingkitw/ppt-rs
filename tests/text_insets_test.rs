//! End-to-end tests for configurable slide text insets
//! (python-pptx `TextFrame.margin_*` parity).

use std::io::{Cursor, Read};

use ppt_rs::core::validate_package_bytes;
use ppt_rs::generator::{AutoFit, SlideContent, TextInsets, create_pptx_with_content};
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
fn custom_insets_land_on_title_and_body_and_validate() {
    let insets = TextInsets::new(0, 200_000, 100_000, 300_000);
    let bytes = create_pptx_with_content(
        "Insets",
        vec![SlideContent::new("Tight title")
            .add_bullet("Body text")
            .text_insets(insets)],
    )
    .unwrap();

    assert!(
        validate_package_bytes(&bytes).is_valid(),
        "insets deck must pass the zero-repair gate"
    );

    let xml = slide1_xml(&bytes);
    let inset_attrs = "lIns=\"0\" rIns=\"200000\" tIns=\"100000\" bIns=\"300000\"";
    assert_eq!(
        xml.matches(inset_attrs).count(),
        2,
        "title and body bodyPr must both carry the custom insets"
    );
}

#[test]
fn insets_are_absent_by_default() {
    let bytes = create_pptx_with_content(
        "Default",
        vec![SlideContent::new("Plain").add_bullet("Body text")],
    )
    .unwrap();
    assert!(validate_package_bytes(&bytes).is_valid());

    let xml = slide1_xml(&bytes);
    assert!(!xml.contains("lIns="), "default deck must emit no inset attributes");
}

#[test]
fn insets_and_autofit_combine_on_one_body_pr() {
    let bytes = create_pptx_with_content(
        "Combined",
        vec![SlideContent::new("Both")
            .add_bullet("Body text")
            .text_insets(TextInsets::new(50_000, 50_000, 50_000, 50_000))
            .autofit(AutoFit::ShrinkText)],
    )
    .unwrap();
    assert!(validate_package_bytes(&bytes).is_valid());

    let xml = slide1_xml(&bytes);
    assert!(
        xml.contains("lIns=\"50000\" rIns=\"50000\" tIns=\"50000\" bIns=\"50000\"><a:normAutofit/>"),
        "insets must be attributes and autofit the first child of the same bodyPr"
    );
}
