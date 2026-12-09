//! Python bindings (PyPI / `pip install ppt-rs`) via PyO3.
// `#[pyfunction]` + `PyResult` return triggers clippy's `useless_conversion`
// on the macro-generated wrapper (identity conversion); no user-code `.into()`
// exists here.
#![allow(unsafe_op_in_unsafe_fn, clippy::useless_conversion)]

use crate::core::{
    PackageValidationIssue, PackageValidationReport, ValidationCategory, ValidationSeverity,
    validate_package_bytes,
};
use crate::exc::PptxError;
use crate::generator::{SlideContent, create_pptx_with_content};
use crate::import::parse_html;
use crate::oxml::extract_slide_texts_from_bytes;
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyAny, PyDict, PyList, PyTuple};

fn map_err(err: PptxError) -> PyErr {
    PyValueError::new_err(err.to_string())
}

fn map_parse_err(err: String) -> PyErr {
    PyValueError::new_err(err)
}

fn validation_category_name(category: ValidationCategory) -> &'static str {
    match category {
        ValidationCategory::MissingPart => "missing_part",
        ValidationCategory::Relationship => "relationship",
        ValidationCategory::ContentType => "content_type",
        ValidationCategory::Presentation => "presentation",
        ValidationCategory::SlideMaster => "slide_master",
        ValidationCategory::Slide => "slide",
        ValidationCategory::Chart => "chart",
        ValidationCategory::Xml => "xml",
        ValidationCategory::Theme => "theme",
    }
}

fn validation_severity_name(severity: ValidationSeverity) -> &'static str {
    match severity {
        ValidationSeverity::Warning => "warning",
        ValidationSeverity::Error => "error",
    }
}

fn report_to_dict<'py>(
    py: Python<'py>,
    report: &PackageValidationReport,
) -> PyResult<Bound<'py, PyDict>> {
    let dict = PyDict::new_bound(py);
    dict.set_item("valid", report.is_valid())?;
    dict.set_item("error_count", report.error_count())?;
    dict.set_item("warning_count", report.warning_count())?;
    let issues = PyList::empty_bound(py);
    for issue in &report.issues {
        issues.append(issue_to_dict(py, issue)?)?;
    }
    dict.set_item("issues", issues)?;
    Ok(dict)
}

fn issue_to_dict<'py>(
    py: Python<'py>,
    issue: &PackageValidationIssue,
) -> PyResult<Bound<'py, PyDict>> {
    let d = PyDict::new_bound(py);
    d.set_item("category", validation_category_name(issue.category))?;
    d.set_item("severity", validation_severity_name(issue.severity))?;
    d.set_item("message", &issue.message)?;
    d.set_item("path", &issue.path)?;
    Ok(d)
}

/// Extract the bullet strings from a Python sequence of strings.
fn bullets_from_py(value: Option<Bound<'_, PyAny>>, index: usize) -> PyResult<Vec<String>> {
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    let list = value.downcast::<PyList>().map_err(|_| {
        PyTypeError::new_err(format!("slides[{index}].bullets must be a list of strings"))
    })?;
    let mut out = Vec::with_capacity(list.len());
    for (j, item) in list.iter().enumerate() {
        let text: String = item.extract().map_err(|_| {
            PyTypeError::new_err(format!("slides[{index}].bullets[{j}] must be a string"))
        })?;
        out.push(text);
    }
    Ok(out)
}

/// Build a slide from a `[title, bullets?]` sequence — a Python `list` or a
/// `tuple` (both are accepted so `("Title", ["a"])` works like `["Title", ["a"]]`).
fn slide_from_sequence(seq: &Bound<'_, PyAny>, index: usize) -> PyResult<SlideContent> {
    let len = seq.len()?;
    if len < 1 {
        return Err(PyValueError::new_err(format!(
            "slides[{index}]: expected [title, bullets?] with at least a title"
        )));
    }
    let title: String = seq.get_item(0)?.extract()?;
    let bullets = if len >= 2 {
        bullets_from_py(Some(seq.get_item(1)?), index)?
    } else {
        Vec::new()
    };
    let mut content = SlideContent::new(&title);
    for text in &bullets {
        content = content.add_bullet(text);
    }
    Ok(content)
}

fn slides_from_py(slides: &Bound<'_, PyList>) -> PyResult<Vec<SlideContent>> {
    let mut out = Vec::with_capacity(slides.len());
    for (i, item) in slides.iter().enumerate() {
        let slide = if let Ok(dict) = item.downcast::<PyDict>() {
            let title: String = dict
                .get_item("title")?
                .and_then(|v| v.extract().ok())
                .ok_or_else(|| {
                    PyValueError::new_err(format!("slides[{i}]: missing or invalid 'title'"))
                })?;
            let bullets = bullets_from_py(dict.get_item("bullets")?, i)?;
            let mut content = SlideContent::new(&title);
            for text in &bullets {
                content = content.add_bullet(text);
            }
            content
        } else if item.downcast::<PyList>().is_ok() || item.downcast::<PyTuple>().is_ok() {
            slide_from_sequence(&item, i)?
        } else {
            return Err(PyTypeError::new_err(format!(
                "slides[{i}]: expected dict with title/bullets, or a [title, bullets] list/tuple"
            )));
        };
        out.push(slide);
    }
    Ok(out)
}

#[pyfunction]
pub fn version() -> &'static str {
    crate::VERSION
}

#[pyfunction]
#[pyo3(signature = (markdown, title=None))]
pub fn markdown_to_pptx(markdown: &str, title: Option<String>) -> PyResult<Vec<u8>> {
    let slides =
        crate::cli::parse_markdown(markdown).map_err(map_parse_err)?;
    if slides.is_empty() {
        return Err(PyValueError::new_err("Markdown produced no slides"));
    }
    let title = title.unwrap_or_else(|| "Presentation from Markdown".into());
    create_pptx_with_content(&title, slides).map_err(map_err)
}

#[pyfunction]
#[pyo3(signature = (html, title=None))]
pub fn html_to_pptx(html: &str, title: Option<String>) -> PyResult<Vec<u8>> {
    let slides = parse_html(html).map_err(map_parse_err)?;
    if slides.is_empty() {
        return Err(PyValueError::new_err("HTML produced no slides"));
    }
    let title = title.unwrap_or_else(|| "Presentation from HTML".into());
    create_pptx_with_content(&title, slides).map_err(map_err)
}

#[pyfunction]
#[pyo3(signature = (title, slides))]
pub fn create_presentation(title: &str, slides: &Bound<'_, PyList>) -> PyResult<Vec<u8>> {
    let slide_models = slides_from_py(slides)?;
    if slide_models.is_empty() {
        return Err(PyValueError::new_err("slides must not be empty"));
    }
    create_pptx_with_content(title, slide_models).map_err(map_err)
}

#[pyfunction]
pub fn validate_pptx<'py>(py: Python<'py>, data: &[u8]) -> PyResult<Bound<'py, PyDict>> {
    let report = validate_package_bytes(data);
    report_to_dict(py, &report)
}

#[pyfunction]
pub fn extract_text(data: &[u8]) -> PyResult<Vec<Vec<String>>> {
    extract_slide_texts_from_bytes(data).map_err(map_err)
}

#[pymodule]
fn _native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(version, m)?)?;
    m.add_function(wrap_pyfunction!(markdown_to_pptx, m)?)?;
    m.add_function(wrap_pyfunction!(html_to_pptx, m)?)?;
    m.add_function(wrap_pyfunction!(create_presentation, m)?)?;
    m.add_function(wrap_pyfunction!(validate_pptx, m)?)?;
    m.add_function(wrap_pyfunction!(extract_text, m)?)?;
    m.add("__version__", crate::VERSION)?;
    Ok(())
}
