//! Rust-level coverage for the PyO3 bindings (`python` feature).
//!
//! The Python surface is normally exercised through `maturin develop` +
//! `pytest python/tests`. These tests cover the same code paths from Rust so
//! `cargo test --features python` catches binding regressions without a
//! maturin/Python toolchain in the loop.
//!
//! Linking note: the crate builds PyO3 *without* `extension-module` (that flag
//! is added by `[tool.maturin] features` for wheel builds only). That keeps
//! `cargo test --all-features` linkable, at the cost of linking against
//! libpython — so this file only compiles when the `python` feature is on.

#![cfg(feature = "python")]

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};

/// Initialize the embedded interpreter once per test process.
///
/// `prepare_freethreaded_python` is idempotent (it uses a `call_once`), so
/// every test can call it without coordinating.
fn interpreter() {
    pyo3::prepare_freethreaded_python();
}

#[test]
fn version_matches_crate_version() {
    assert_eq!(ppt_rs::python::version(), ppt_rs::VERSION);
}

#[test]
fn markdown_to_pptx_produces_a_valid_package() {
    let md = "# Hello\n- From Rust\n\n# Second\n- Slide";
    let bytes = ppt_rs::python::markdown_to_pptx(md, Some("Py test".into()))
        .expect("markdown converts");
    assert_eq!(&bytes[..2], b"PK");
    let report = ppt_rs::validate_package_bytes(&bytes);
    assert!(
        report.is_valid(),
        "generated package must validate: {:?}",
        report.issues
    );
}

#[test]
fn markdown_to_pptx_accepts_a_default_title() {
    let bytes = ppt_rs::python::markdown_to_pptx("# Only a title", None).expect("markdown converts");
    assert_eq!(&bytes[..2], b"PK");
}

#[test]
fn html_to_pptx_produces_a_valid_package() {
    let html = "<h1>Title</h1><ul><li>Bullet</li></ul>";
    let bytes = ppt_rs::python::html_to_pptx(html, Some("HTML".into())).expect("html converts");
    assert_eq!(&bytes[..2], b"PK");
    assert!(ppt_rs::validate_package_bytes(&bytes).is_valid());
}

#[test]
fn create_presentation_accepts_dict_slides() {
    interpreter();
    Python::with_gil(|py| {
        let slides = PyList::new_bound(
            py,
            [
                ("Intro", vec!["pure Rust", "valid pptx"]),
                ("Outro", vec!["done"]),
            ],
        );
        let bytes = ppt_rs::python::create_presentation("API", &slides).expect("slides convert");
        assert_eq!(&bytes[..2], b"PK");
        assert!(ppt_rs::validate_package_bytes(&bytes).is_valid());
    });
}

#[test]
fn create_presentation_reports_missing_titles() {
    interpreter();
    Python::with_gil(|py| {
        // A slide dict without a "title" key is rejected with a helpful message.
        let slide = PyDict::new_bound(py);
        slide.set_item("bullets", vec!["orphan bullet"]).unwrap();
        let slides = PyList::empty_bound(py);
        slides.append(&slide).unwrap();

        let err = ppt_rs::python::create_presentation("API", &slides)
            .expect_err("a slide without a title is rejected");
        assert!(err.to_string().contains("title"), "unexpected error: {err}");
    });
}

#[test]
fn validate_pptx_returns_a_structured_report() {
    interpreter();
    Python::with_gil(|py| {
        let bytes = ppt_rs::python::markdown_to_pptx("# Report", Some("R".into())).unwrap();
        let report = ppt_rs::python::validate_pptx(py, &bytes).expect("report builds");
        assert!(report.get_item("valid").unwrap().unwrap().is_truthy().unwrap());
        assert_eq!(
            report
                .get_item("error_count")
                .unwrap()
                .unwrap()
                .extract::<usize>()
                .unwrap(),
            0
        );
        assert!(
            report
                .get_item("issues")
                .unwrap()
                .unwrap()
                .extract::<Vec<Py<PyAny>>>()
                .unwrap()
                .is_empty()
        );
    });
}

#[test]
fn extract_text_returns_one_entry_per_slide() {
    interpreter();
    Python::with_gil(|py| {
        let bytes = ppt_rs::python::markdown_to_pptx("# One\n- a\n\n# Two\n- b", None).unwrap();
        let texts = ppt_rs::python::extract_text(&bytes).expect("text extracted");
        assert_eq!(texts.len(), 2);
        assert!(texts[0].iter().any(|t| t.contains("One")));
        assert!(texts[1].iter().any(|t| t.contains("Two")));
    });
}
