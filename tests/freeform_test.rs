//! End-to-end tests for the freeform / custom-geometry builder
//! (python-pptx `SlideShapes.build_freeform()` parity).

use std::io::{Cursor, Read};

use ppt_rs::core::validate_package_bytes;
use ppt_rs::generator::{FreeformBuilder, ShapeFill, SlideContent, create_pptx_with_content};
use ppt_rs::oxml::PresentationReader;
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

/// A closed triangle with corners at (1", 1"), (3", 1"), (2", 3").
fn filled_triangle() -> ppt_rs::generator::Shape {
    FreeformBuilder::new(914_400, 914_400)
        .add_line_segments(&[(2_743_200, 914_400), (1_828_800, 2_743_200)])
        .close_path()
        .build()
        .unwrap()
        .with_fill(ShapeFill::new("4472C4"))
}

#[test]
fn freeform_triangle_generates_custgeom_and_validates() {
    let shape = filled_triangle();
    let bytes = create_pptx_with_content(
        "Freeform",
        vec![SlideContent::new("Triangle").with_shapes(vec![shape])],
    )
    .unwrap();

    assert!(
        validate_package_bytes(&bytes).is_valid(),
        "freeform deck must pass the zero-repair gate"
    );

    let xml = slide1_xml(&bytes);
    assert!(xml.contains("<a:custGeom>"));
    assert!(xml.contains("<a:moveTo><a:pt x=\"0\" y=\"0\"/></a:moveTo>"));
    assert!(xml.contains("<a:lnTo><a:pt x=\"1828800\" y=\"0\"/></a:lnTo>"));
    assert!(xml.contains("<a:lnTo><a:pt x=\"914400\" y=\"1828800\"/></a:lnTo>"));
    assert!(xml.contains("<a:close/>"));
    assert!(xml.contains("<a:path w=\"1828800\" h=\"1828800\">"));
    assert!(xml.contains("<a:ext cx=\"1828800\" cy=\"1828800\"/>"));
    assert!(xml.contains("<a:off x=\"914400\" y=\"914400\"/>"));
    // Placeholder shapes legitimately emit prstGeom prst="rect"; the invariant
    // is that the freeform itself must not fall back to a (nonexistent) preset.
    assert!(!xml.contains("prst=\"freeform\""));
    assert!(xml.contains("<a:solidFill>"));
    assert!(xml.contains("val=\"4472C4\""));
}

#[test]
fn freeform_deck_round_trips_shape_count_through_presentation_reader() {
    let shapes = vec![
        filled_triangle(),
        FreeformBuilder::new(4_000_000, 4_000_000)
            .add_line_segments(&[(5_000_000, 4_500_000)])
            .build()
            .unwrap(),
    ];
    let bytes = create_pptx_with_content(
        "Freeform",
        vec![SlideContent::new("Shapes").with_shapes(shapes)],
    )
    .unwrap();

    let reader = PresentationReader::open_bytes(&bytes).unwrap();
    assert_eq!(reader.slide_count(), 1);
    let slides = reader.get_all_slides().unwrap();
    // Title placeholder + the two freeform shapes.
    assert_eq!(slides[0].shapes.len(), 3, "all shapes must survive import");
}

#[test]
fn freeform_builder_rejects_degenerate_paths() {
    assert!(FreeformBuilder::new(0, 0).build().is_err());
    assert!(
        FreeformBuilder::new(0, 0)
            .add_line_segments(&[(1_000_000, 0)])
            .build()
            .is_err(),
        "a zero-height bounding box must be rejected"
    );
}
