//! Table and TableBuilder for constructing tables

use super::row::TableRow;
use crate::core::ElementPlacement;
use crate::generator::constants::{CONTENT_X, CONTENT_Y_START, SLIDE_HEIGHT};

const DEFAULT_ROW_HEIGHT: u32 = 400_000;
const TABLE_BOTTOM_MARGIN: u32 = 400_000;

/// Table definition with rows and positioning
#[derive(Clone, Debug)]
pub struct Table {
    /// Table rows
    pub rows: Vec<TableRow>,
    /// Column widths in EMU
    pub column_widths: Vec<u32>,
    /// X position in EMU
    pub x: u32,
    /// Y position in EMU
    pub y: u32,
}

impl Table {
    /// Create a new table with explicit rows, column widths, and position
    pub fn new(rows: Vec<TableRow>, column_widths: Vec<u32>, x: u32, y: u32) -> Self {
        Table {
            rows,
            column_widths,
            x,
            y,
        }
    }

    /// Create a table from raw data (2D string array)
    pub fn from_data(data: Vec<Vec<&str>>, column_widths: Vec<u32>, x: u32, y: u32) -> Self {
        use super::cell::TableCell;

        let rows = data
            .into_iter()
            .map(|row_data| TableRow::new(row_data.into_iter().map(TableCell::new).collect()))
            .collect();

        Table {
            rows,
            column_widths,
            x,
            y,
        }
    }

    /// Calculate total table width
    pub fn width(&self) -> u32 {
        self.column_widths.iter().sum()
    }

    /// Calculate total table height based on row heights
    pub fn height(&self) -> u32 {
        self.rows
            .iter()
            .map(|row| row.height.unwrap_or(400000))
            .sum()
    }

    /// Get the number of rows
    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    /// Get the number of columns
    pub fn column_count(&self) -> usize {
        self.column_widths.len()
    }
}

/// Builder for creating tables with fluent API
#[derive(Clone, Debug)]
pub struct TableBuilder {
    column_widths: Vec<u32>,
    rows: Vec<TableRow>,
    placement: ElementPlacement,
    position_set: bool,
}

impl TableBuilder {
    /// Create a new table builder with column widths
    pub fn new(column_widths: Vec<u32>) -> Self {
        TableBuilder {
            column_widths,
            rows: Vec::new(),
            placement: ElementPlacement::new(),
            position_set: false,
        }
    }

    /// Add a row to the table
    pub fn add_row(mut self, row: TableRow) -> Self {
        self.rows.push(row);
        self
    }

    /// Set table position
    pub fn position(mut self, x: u32, y: u32) -> Self {
        self.placement.set_position(x, y);
        self.position_set = true;
        self
    }

    /// Add a simple row from strings
    pub fn add_simple_row(mut self, cells: Vec<&str>) -> Self {
        let row = TableRow::new(cells.into_iter().map(super::cell::TableCell::new).collect());
        self.rows.push(row);
        self
    }

    /// Build the final table
    pub fn build(self) -> Table {
        Table {
            rows: self.rows,
            column_widths: self.column_widths,
            x: self.placement.x,
            y: self.placement.y,
        }
    }

    /// Build table pages sized to the available slide height, repeating the
    /// first `header_rows` rows on every page after the first. When no explicit
    /// position is set, pages start below the title area.
    pub fn build_pages(self, header_rows: usize) -> Vec<Table> {
        let position_set = self.position_set;
        let mut table = self.build();
        if table.rows.is_empty() {
            return vec![table];
        }

        if !position_set {
            table.x = CONTENT_X;
            table.y = CONTENT_Y_START;
        }

        let repeated_header_rows = header_rows.min(table.rows.len());
        let max_height = SLIDE_HEIGHT
            .saturating_sub(table.y)
            .saturating_sub(TABLE_BOTTOM_MARGIN);
        let mut pages = Vec::new();
        let mut next_row = 0;

        while next_row < table.rows.len() {
            let first_page = pages.is_empty();
            let mut rows = Vec::new();
            let mut height = 0u32;
            let mut data_rows = 0usize;

            if !first_page {
                for row in &table.rows[..repeated_header_rows] {
                    height = height.saturating_add(row.height.unwrap_or(DEFAULT_ROW_HEIGHT));
                    rows.push(row.clone());
                }
            }

            while next_row < table.rows.len() {
                let row = &table.rows[next_row];
                let is_first_page_header = first_page && next_row < repeated_header_rows;
                let row_height = row.height.unwrap_or(DEFAULT_ROW_HEIGHT);
                if height.saturating_add(row_height) > max_height && data_rows > 0 {
                    break;
                }

                rows.push(row.clone());
                height = height.saturating_add(row_height);
                next_row += 1;
                if !is_first_page_header {
                    data_rows += 1;
                }
            }

            pages.push(Table::new(
                rows,
                table.column_widths.clone(),
                table.x,
                table.y,
            ));
        }

        pages
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generator::table::cell::TableCell;

    #[test]
    fn test_table_from_data() {
        let table = Table::from_data(
            vec![vec!["A", "B"], vec!["1", "2"]],
            vec![1000000, 1000000],
            0,
            0,
        );
        assert_eq!(table.row_count(), 2);
        assert_eq!(table.column_count(), 2);
    }

    #[test]
    fn test_table_dimensions() {
        let table = Table::from_data(
            vec![vec!["A", "B", "C"]],
            vec![1000000, 1500000, 2000000],
            0,
            0,
        );
        assert_eq!(table.width(), 4500000);
    }

    #[test]
    fn test_table_builder() {
        let table = TableBuilder::new(vec![1000000, 1000000])
            .add_row(TableRow::new(vec![
                TableCell::new("Header 1"),
                TableCell::new("Header 2"),
            ]))
            .add_row(TableRow::new(vec![
                TableCell::new("Data 1"),
                TableCell::new("Data 2"),
            ]))
            .position(500000, 1000000)
            .build();

        assert_eq!(table.row_count(), 2);
        assert_eq!(table.x, 500000);
        assert_eq!(table.y, 1000000);
    }

    #[test]
    fn build_pages_repeats_headers_and_preserves_rows() {
        let mut builder =
            TableBuilder::new(vec![1_000_000, 1_000_000]).add_simple_row(vec!["Item", "Value"]);
        for index in 0..100 {
            builder = builder.add_row(TableRow::new(vec![
                TableCell::new(&format!("Row {index}")),
                TableCell::new(&format!("Value {index}")),
            ]));
        }

        let pages = builder.build_pages(1);
        assert_eq!(pages.len(), 10);
        assert!(pages.iter().all(|page| page.y == CONTENT_Y_START));
        assert!(pages
            .iter()
            .all(|page| page.rows[0].cells[0].text == "Item"));
        assert_eq!(
            pages.iter().map(|page| page.row_count() - 1).sum::<usize>(),
            100
        );
    }

    #[test]
    fn build_pages_preserves_explicit_origin_position() {
        let pages = TableBuilder::new(vec![1_000_000])
            .add_simple_row(vec!["Header"])
            .position(0, 0)
            .build_pages(1);
        assert_eq!((pages[0].x, pages[0].y), (0, 0));
    }
}
