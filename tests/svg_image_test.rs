//! End-to-end tests for SVG image support: raster fallback blip plus the
//! `asvg:svgBlip` extension (the two-part mechanism PowerPoint requires).

use std::io::{Cursor, Read};

use ppt_rs::core::validate_package_bytes;
use ppt_rs::generator::{ImageBuilder, Image, SlideContent, create_pptx_with_content};
use zip::ZipArchive;

const SVG_BYTES: &[u8] =
    br#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><rect width="100" height="100" fill="royalblue"/></svg>"#;

/// Minimal valid 1×1 PNG (transparent).
const PNG_BYTES: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0,
    0, 0, 31, 21, 196, 137, 0, 0, 0, 10, 73, 68, 65, 84, 120, 156, 99, 0, 1, 0, 0, 5, 0, 1, 13,
    10, 45, 180, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];

fn read_part(bytes: &[u8], name: &str) -> String {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    archive
        .by_name(name)
        .unwrap_or_else(|_| panic!("part {name} missing"))
        .read_to_string(&mut xml)
        .unwrap();
    xml
}

fn part_names(bytes: &[u8]) -> Vec<String> {
    let archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    archive.file_names().map(|n| n.unwrap().into_owned().to_string()).collect()
}

#[test]
fn svg_image_with_fallback_embeds_both_parts_and_validates() {
    let image = ImageBuilder::svg(
        SVG_BYTES.to_vec(),
        PNG_BYTES.to_vec(),
        952_500,
        952_500,
    )
    .build();
    let bytes = create_pptx_with_content(
        "SVG",
        vec![SlideContent::new("Vector").with_images(vec![image])],
    )
    .unwrap();

    assert!(
        validate_package_bytes(&bytes).is_valid(),
        "SVG deck must pass the zero-repair gate"
    );

    // Both parts exist: the raster fallback and the vector source.
    let names = part_names(&bytes);
    assert!(names.iter().any(|n| n.ends_with(".svg")), "SVG part missing: {names:?}");
    assert!(names.iter().any(|n| n.ends_with(".png")), "PNG fallback missing: {names:?}");

    // The pic's blip embeds the raster and references the SVG via svgBlip.
    let slide_xml = read_part(&bytes, "ppt/slides/slide1.xml");
    assert!(slide_xml.contains(r#"<a:blip r:embed="rId2">"#));
    assert!(slide_xml.contains(r#"uri="{96DAC541-7B7A-43D3-8B79-37D633B846F1}""#));
    assert!(slide_xml.contains(r#"<asvg:svgBlip xmlns:asvg="http://schemas.microsoft.com/office/drawing/2016/SVG/main" r:embed="rId3"/>"#));

    // Two image relationships: the raster blip and the vector part.
    let rels = read_part(&bytes, "ppt/slides/_rels/slide1.xml.rels");
    assert_eq!(rels.matches("relationships/image").count(), 2);

    // Content types register the SVG extension.
    let content_types = read_part(&bytes, "[Content_Types].xml");
    assert!(
        content_types.contains(r#"<Default Extension="svg" ContentType="image/svg+xml"/>"#)
    );
}

#[test]
fn svg_image_without_fallback_keeps_single_bare_blip() {
    let image = Image::from_bytes(SVG_BYTES.to_vec(), 952_500, 952_500, "SVG");
    let bytes = create_pptx_with_content(
        "SVG",
        vec![SlideContent::new("Vector").with_images(vec![image])],
    )
    .unwrap();
    assert!(validate_package_bytes(&bytes).is_valid());

    let slide_xml = read_part(&bytes, "ppt/slides/slide1.xml");
    assert!(slide_xml.contains(r#"<a:blip r:embed="rId2"/>"#));
    assert!(!slide_xml.contains("svgBlip"));
    let rels = read_part(&bytes, "ppt/slides/_rels/slide1.xml.rels");
    assert_eq!(rels.matches("relationships/image").count(), 1);
}

#[test]
fn raster_images_emit_no_svg_extension() {
    let image = Image::from_bytes(PNG_BYTES.to_vec(), 952_500, 952_500, "PNG");
    let bytes = create_pptx_with_content(
        "Raster",
        vec![SlideContent::new("Photo").with_images(vec![image])],
    )
    .unwrap();
    assert!(validate_package_bytes(&bytes).is_valid());

    let slide_xml = read_part(&bytes, "ppt/slides/slide1.xml");
    assert!(slide_xml.contains(r#"<a:blip r:embed="rId2"/>"#));
    assert!(!slide_xml.contains("svgBlip"));
}
