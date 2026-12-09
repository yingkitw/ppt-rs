//! TextFrame - container for paragraphs

use super::TextAnchor;
use super::paragraph::Paragraph;
use crate::core::ToXml;

/// Text autofit behavior for a text frame (python-pptx `TextFrame.auto_size` parity).
///
/// The autofit element must be the first child of `<a:bodyPr>` (schema order:
/// `prstTxWarp?`, then the autofit choice).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutoFit {
    /// `<a:noAutofit/>` — explicitly disable autofit (python-pptx `MSO_AUTO_SIZE.NONE`).
    None,
    /// `<a:normAutofit/>` — shrink text on overflow (python-pptx `MSO_AUTO_SIZE.TEXT_TO_FIT_SHAPE`).
    ShrinkText,
    /// `<a:spAutoFit/>` — grow the shape to fit the text (python-pptx `MSO_AUTO_SIZE.SHAPE_TO_FIT_TEXT`).
    ResizeShape,
}

impl AutoFit {
    /// The OOXML child element for this autofit mode.
    pub fn to_xml(self) -> &'static str {
        match self {
            AutoFit::None => "<a:noAutofit/>",
            AutoFit::ShrinkText => "<a:normAutofit/>",
            AutoFit::ResizeShape => "<a:spAutoFit/>",
        }
    }
}

/// Text frame insets in EMU (python-pptx `TextFrame.margin_left/right/top/bottom`
/// parity; OOXML `lIns`/`rIns`/`tIns`/`bIns` on `<a:bodyPr>`).
///
/// PowerPoint's defaults are 91440 EMU (0.1") left/right and 45720 EMU (0.05")
/// top/bottom; unset insets emit no attributes so those defaults apply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextInsets {
    pub left: u32,
    pub right: u32,
    pub top: u32,
    pub bottom: u32,
}

impl TextInsets {
    /// Create insets from EMU values.
    pub fn new(left: u32, right: u32, top: u32, bottom: u32) -> Self {
        TextInsets {
            left,
            right,
            top,
            bottom,
        }
    }

    /// The OOXML attribute string for these insets (leading space included).
    pub(crate) fn to_attrs(self) -> String {
        format!(
            " lIns=\"{}\" rIns=\"{}\" tIns=\"{}\" bIns=\"{}\"",
            self.left, self.right, self.top, self.bottom
        )
    }
}

/// A text frame containing paragraphs
#[derive(Clone, Debug)]
pub struct TextFrame {
    pub paragraphs: Vec<Paragraph>,
    pub anchor: TextAnchor,
    pub wrap: bool,
    pub margin_left: u32,
    pub margin_right: u32,
    pub margin_top: u32,
    pub margin_bottom: u32,
    /// Autofit mode; `None` emits no autofit element (PowerPoint inherits the layout default).
    pub autofit: Option<AutoFit>,
}

impl TextFrame {
    /// Create a new empty text frame
    pub fn new() -> Self {
        TextFrame {
            paragraphs: Vec::new(),
            anchor: TextAnchor::Top,
            wrap: true,
            margin_left: 91440, // 0.1 inch
            margin_right: 91440,
            margin_top: 45720, // 0.05 inch
            margin_bottom: 45720,
            autofit: None,
        }
    }

    /// Create with a single paragraph
    pub fn with_text(text: &str) -> Self {
        let mut tf = Self::new();
        tf.paragraphs.push(Paragraph::with_text(text));
        tf
    }

    /// Add a paragraph
    pub fn add_paragraph(mut self, para: Paragraph) -> Self {
        self.paragraphs.push(para);
        self
    }

    /// Add plain text as a paragraph
    pub fn add_text(mut self, text: &str) -> Self {
        self.paragraphs.push(Paragraph::with_text(text));
        self
    }

    /// Set vertical anchor
    pub fn anchor(mut self, anchor: TextAnchor) -> Self {
        self.anchor = anchor;
        self
    }

    /// Set margins (in EMU)
    pub fn margins(mut self, left: u32, right: u32, top: u32, bottom: u32) -> Self {
        self.margin_left = left;
        self.margin_right = right;
        self.margin_top = top;
        self.margin_bottom = bottom;
        self
    }

    /// Set the autofit mode (python-pptx `TextFrame.auto_size` parity)
    pub fn autofit(mut self, autofit: AutoFit) -> Self {
        self.autofit = Some(autofit);
        self
    }

    /// Generate XML for this text frame
    pub fn to_xml(&self) -> String {
        let wrap = if self.wrap { "square" } else { "none" };

        let body_pr = match self.autofit {
            Some(fit) => format!(
                r#"<a:bodyPr wrap="{wrap}" lIns="{}" rIns="{}" tIns="{}" bIns="{}" anchor="{}">{}</a:bodyPr>"#,
                self.margin_left,
                self.margin_right,
                self.margin_top,
                self.margin_bottom,
                self.anchor.to_xml(),
                fit.to_xml()
            ),
            None => format!(
                r#"<a:bodyPr wrap="{wrap}" lIns="{}" rIns="{}" tIns="{}" bIns="{}" anchor="{}"/>"#,
                self.margin_left,
                self.margin_right,
                self.margin_top,
                self.margin_bottom,
                self.anchor.to_xml()
            ),
        };

        let mut xml = format!(r#"<p:txBody>{body_pr}<a:lstStyle/>"#);

        for para in &self.paragraphs {
            xml.push_str(&para.to_xml());
        }

        // Add empty paragraph if none
        if self.paragraphs.is_empty() {
            xml.push_str("<a:p><a:endParaRPr/></a:p>");
        }

        xml.push_str("</p:txBody>");
        xml
    }
}

impl ToXml for TextFrame {
    fn to_xml(&self) -> String {
        TextFrame::to_xml(self)
    }
}

impl Default for TextFrame {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generator::text::TextAlign;

    #[test]
    fn test_text_frame_to_xml() {
        let tf = TextFrame::new()
            .add_paragraph(Paragraph::with_text("Title").align(TextAlign::Center))
            .add_paragraph(Paragraph::with_text("Content"))
            .anchor(TextAnchor::Middle);

        let xml = tf.to_xml();

        assert!(xml.contains("<p:txBody>"));
        assert!(xml.contains("anchor=\"ctr\""));
        assert!(xml.contains("Title"));
        assert!(xml.contains("Content"));
    }

    #[test]
    fn autofit_emits_each_variant_as_first_body_pr_child() {
        for (fit, element) in [
            (AutoFit::None, "<a:noAutofit/>"),
            (AutoFit::ShrinkText, "<a:normAutofit/>"),
            (AutoFit::ResizeShape, "<a:spAutoFit/>"),
        ] {
            let xml = TextFrame::with_text("Overflowing body").autofit(fit).to_xml();
            // Everything between the `<a:bodyPr …>` open tag and `</a:bodyPr>`
            // is the element's child content — the autofit element must come
            // first (schema order: `prstTxWarp?`, then the autofit choice).
            let body_pr = xml
                .split("<a:bodyPr ")
                .nth(1)
                .expect("bodyPr present")
                .split("</a:bodyPr>")
                .next()
                .expect("bodyPr closed");
            let children = body_pr
                .split_once('>')
                .map(|(_, rest)| rest)
                .expect("bodyPr open tag closed");
            assert!(
                children.starts_with(element),
                "{fit:?} must be the first bodyPr child, got: {children}"
            );
        }
    }

    #[test]
    fn default_text_frame_emits_no_autofit_element() {
        let xml = TextFrame::with_text("Plain").to_xml();
        assert!(xml.contains("<a:bodyPr wrap=\"square\""));
        assert!(xml.contains("anchor=\"t\"/>"));
        assert!(!xml.contains("Autofit"));
    }

    #[test]
    fn text_insets_render_as_body_pr_attributes() {
        let insets = TextInsets::new(0, 200_000, 100_000, 300_000);
        assert_eq!(
            insets.to_attrs(),
            " lIns=\"0\" rIns=\"200000\" tIns=\"100000\" bIns=\"300000\""
        );
    }
}
