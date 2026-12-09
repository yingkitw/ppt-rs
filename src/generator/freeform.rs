//! Freeform shapes: arbitrary polyline geometry via `<a:custGeom>` (python-pptx
//! `SlideShapes.build_freeform()` parity).
//!
//! Points are given in absolute EMU; [`FreeformBuilder::build`] computes the
//! bounding box, positions the shape at its top-left corner, and normalizes the
//! path points into the shape's local coordinate space.

use crate::exc::{PptxError, Result};
use crate::generator::shapes::{Shape, ShapeType};

/// Custom geometry for a shape, emitted as `<a:custGeom>`.
///
/// `points` are in the shape's local coordinate space (EMU, relative to the
/// shape's top-left corner): the first point is the `<a:moveTo>`, the rest are
/// `<a:lnTo>` segments, and `close` appends `<a:close/>`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CustomGeometry {
    /// Path coordinate-space width (EMU); matches the shape extent.
    pub width: u32,
    /// Path coordinate-space height (EMU); matches the shape extent.
    pub height: u32,
    /// Path points: `points[0]` is the `<a:moveTo>`, the rest are `<a:lnTo>`.
    pub points: Vec<(u32, u32)>,
    /// Whether the path ends with `<a:close/>`.
    pub close: bool,
}

impl CustomGeometry {
    /// Generate the `<a:custGeom>` element for this geometry.
    pub fn to_xml(&self) -> String {
        let mut path = String::new();
        for (index, (x, y)) in self.points.iter().enumerate() {
            if index == 0 {
                path.push_str(&format!("<a:moveTo><a:pt x=\"{x}\" y=\"{y}\"/></a:moveTo>"));
            } else {
                path.push_str(&format!("<a:lnTo><a:pt x=\"{x}\" y=\"{y}\"/></a:lnTo>"));
            }
        }
        if self.close {
            path.push_str("<a:close/>");
        }

        format!(
            r#"<a:custGeom>
<a:avLst/>
<a:gdLst/>
<a:ahLst/>
<a:cxnLst/>
<a:rect l="0" t="0" r="{}" b="{}"/>
<a:pathLst>
<a:path w="{}" h="{}">{}</a:path>
</a:pathLst>
</a:custGeom>"#,
            self.width, self.height, self.width, self.height, path
        )
    }
}

/// Builder for freeform shapes from absolute EMU points.
///
/// ```rust
/// use ppt_rs::generator::FreeformBuilder;
///
/// // A closed triangle with corners at (1", 1"), (3", 1"), (2", 3").
/// let triangle = FreeformBuilder::new(914_400, 914_400)
///     .add_line_segments(&[(2_743_200, 914_400), (1_828_800, 2_743_200)])
///     .close_path()
///     .build()
///     .expect("valid freeform");
/// assert_eq!((triangle.x, triangle.y), (914_400, 914_400));
/// ```
#[derive(Clone, Debug)]
pub struct FreeformBuilder {
    points: Vec<(u32, u32)>,
    close: bool,
}

impl FreeformBuilder {
    /// Start a freeform path at the given absolute EMU position.
    pub fn new(start_x: u32, start_y: u32) -> Self {
        FreeformBuilder {
            points: vec![(start_x, start_y)],
            close: false,
        }
    }

    /// Add line segments from the current point through each absolute EMU point.
    pub fn add_line_segments(mut self, points: &[(u32, u32)]) -> Self {
        self.points.extend_from_slice(points);
        self
    }

    /// Close the path back to its start point (`<a:close/>`).
    pub fn close_path(mut self) -> Self {
        self.close = true;
        self
    }

    /// Build the shape: positioned at the bounding-box top-left corner, sized to
    /// the bounding box, with path points normalized into local coordinates.
    ///
    /// Requires at least a start point plus one segment, and a non-degenerate
    /// bounding box (both dimensions ≥ 1 EMU) so the generated package stays
    /// PowerPoint-repair-free.
    pub fn build(self) -> Result<Shape> {
        if self.points.len() < 2 {
            return Err(PptxError::InvalidValue(
                "Freeform needs a start point and at least one line segment".to_string(),
            ));
        }

        let min_x = self.points.iter().map(|point| point.0).min().expect("non-empty");
        let max_x = self.points.iter().map(|point| point.0).max().expect("non-empty");
        let min_y = self.points.iter().map(|point| point.1).min().expect("non-empty");
        let max_y = self.points.iter().map(|point| point.1).max().expect("non-empty");
        let width = max_x - min_x;
        let height = max_y - min_y;
        if width == 0 || height == 0 {
            return Err(PptxError::InvalidValue(
                "Freeform points must span a non-degenerate bounding box".to_string(),
            ));
        }

        let points = self
            .points
            .iter()
            .map(|(x, y)| (x - min_x, y - min_y))
            .collect();

        let mut shape = Shape::new(ShapeType::Freeform, min_x, min_y, width, height);
        shape.custom_geometry = Some(CustomGeometry {
            width,
            height,
            points,
            close: self.close,
        });
        Ok(shape)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generator::shapes_xml::generate_shape_xml;

    fn triangle_builder() -> FreeformBuilder {
        FreeformBuilder::new(914_400, 914_400)
            .add_line_segments(&[(2_743_200, 914_400), (1_828_800, 2_743_200)])
            .close_path()
    }

    #[test]
    fn build_positions_at_bounding_box_and_normalizes_points() {
        let shape = triangle_builder().build().expect("valid freeform");
        assert_eq!(shape.shape_type, ShapeType::Freeform);
        assert_eq!((shape.x, shape.y), (914_400, 914_400));
        assert_eq!((shape.width, shape.height), (1_828_800, 1_828_800));

        let geometry = shape.custom_geometry.expect("geometry set");
        assert!(geometry.close);
        assert_eq!(
            geometry.points,
            vec![(0, 0), (1_828_800, 0), (914_400, 1_828_800)]
        );
    }

    #[test]
    fn build_rejects_degenerate_paths() {
        let single_point = FreeformBuilder::new(0, 0).build();
        assert!(single_point.is_err());

        let flat_line = FreeformBuilder::new(0, 0)
            .add_line_segments(&[(1_000_000, 0)])
            .build();
        assert!(flat_line.is_err());
    }

    #[test]
    fn custgeom_xml_emits_move_to_line_to_and_close() {
        let shape = triangle_builder().build().expect("valid freeform");
        let xml = generate_shape_xml(&shape, 7);
        assert!(xml.contains("<a:custGeom>"));
        assert!(xml.contains("<a:moveTo><a:pt x=\"0\" y=\"0\"/></a:moveTo>"));
        assert!(xml.contains("<a:lnTo><a:pt x=\"1828800\" y=\"0\"/></a:lnTo>"));
        assert!(xml.contains("<a:close/>"));
        assert!(!xml.contains("prstGeom"));
        assert!(xml.contains("<a:ext cx=\"1828800\" cy=\"1828800\"/>"));
    }

    #[test]
    fn open_path_omits_close_element() {
        let shape = FreeformBuilder::new(0, 0)
            .add_line_segments(&[(1_000_000, 1_000_000)])
            .build()
            .expect("valid freeform");
        let xml = generate_shape_xml(&shape, 1);
        assert!(!xml.contains("<a:close/>"));
        assert!(xml.contains("<a:lnTo><a:pt x=\"1000000\" y=\"1000000\"/></a:lnTo>"));
    }
}
