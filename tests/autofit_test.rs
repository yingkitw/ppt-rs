//! End-to-end tests for text autofit control (python-pptx `TextFrame.auto_size` parity).
//!
//! `SlideContent::autofit(...)` must emit the requested autofit element as the
//! first child of every title/body `<a:bodyPr>` on the slide, keep the package
//! valid, and stay absent when not requested (default-off guarantee).

use std::io::{Cursor, Read};

use ppt_rs::core::validate_package_bytes;
use ppt_rs::generator::{AutoFit, SlideContent, create_pptx_with_content};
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

fn overflowing_slide(fit: Option<AutoFit>) -> SlideContent {
    let long_title = "An Extremely Long Slide Title That Would Overflow Its Placeholder Without Autofit";
    let mut slide = SlideContent::new(long_title);
    for index in 0..15 {
        slide = slide.add_bullet(&format!(
            "Bullet point {index} with a deliberately long line of body text that would overflow the body placeholder without autofit enabled."
        ));
    }
    match fit {
        Some(fit) => slide.autofit(fit),
        None => slide,
    }
}

#[test]
fn shrink_text_autofit_lands_on_title_and_body_and_validates() {
    let bytes = create_pptx_with_content("Autofit", vec![overflowing_slide(Some(AutoFit::ShrinkText))])
        .unwrap();

    assert!(
        validate_package_bytes(&bytes).is_valid(),
        "autofit deck must pass the zero-repair gate"
    );

    let xml = slide1_xml(&bytes);
    let title_frame = xml
        .split("<p:ph type=\"title\"/>")
        .nth(1)
        .expect("title shape present");
    let body_frame = xml
        .split("<p:ph type=\"body\" idx=\"1\"/>")
        .nth(1)
        .expect("body shape present");
    for (name, frame) in [("title", title_frame), ("body", body_frame)] {
        let body_pr = frame
            .split("<a:bodyPr ")
            .nth(1)
            .unwrap_or_else(|| panic!("{name} bodyPr present"))
            .split("</a:bodyPr>")
            .next()
            .unwrap();
        let child = body_pr
            .split_once('>')
            .expect("bodyPr has a child slot")
            .1;
        assert!(
            child.starts_with("<a:normAutofit/>"),
            "{name} bodyPr must carry <a:normAutofit/> as its first child, got: {body_pr}"
        );
    }
}

#[test]
fn autofit_is_absent_by_default() {
    let bytes = create_pptx_with_content("Default", vec![overflowing_slide(None)]).unwrap();
    assert!(validate_package_bytes(&bytes).is_valid());

    let xml = slide1_xml(&bytes);
    for element in ["<a:noAutofit/>", "<a:normAutofit/>", "<a:spAutoFit/>"] {
        assert!(
            !xml.contains(element),
            "default deck must emit no autofit element, found {element}"
        );
    }
    assert!(xml.contains("<a:bodyPr wrap=\"square\" rtlCol=\"0\"/>"));
}

#[test]
fn every_autofit_variant_produces_its_element_and_validates() {
    for (fit, element) in [
        (AutoFit::None, "<a:noAutofit/>"),
        (AutoFit::ShrinkText, "<a:normAutofit/>"),
        (AutoFit::ResizeShape, "<a:spAutoFit/>"),
    ] {
        let bytes =
            create_pptx_with_content("Variants", vec![overflowing_slide(Some(fit))]).unwrap();
        assert!(
            validate_package_bytes(&bytes).is_valid(),
            "{fit:?} deck must pass the zero-repair gate"
        );
        let xml = slide1_xml(&bytes);
        assert!(
            xml.contains(&format!("rtlCol=\"0\">{element}")),
            "{fit:?} must emit {element} as the first bodyPr child"
        );
    }
}
