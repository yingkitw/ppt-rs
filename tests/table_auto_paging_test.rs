use ppt_rs::api::Presentation;
use ppt_rs::core::validate_package_bytes;
use ppt_rs::generator::{TableBuilder, TableCell, TableRow};
use ppt_rs::oxml::PresentationReader;

#[test]
fn long_table_spans_slides_and_repeats_header_rows() {
    let mut table =
        TableBuilder::new(vec![2_000_000, 2_000_000]).add_simple_row(vec!["Item", "Value"]);
    let mut expected_rows = Vec::new();
    for index in 0..100 {
        let item = format!("Item {index}");
        let value = format!("Value {index}");
        expected_rows.push((item.clone(), value.clone()));
        table = table.add_row(TableRow::new(vec![
            TableCell::new(&item),
            TableCell::new(&value),
        ]));
    }

    let presentation = Presentation::with_title("Inventory").add_table_pages("Items", table, 1);
    assert!(presentation.slide_count() > 1);

    let bytes = presentation.build().unwrap();
    assert!(validate_package_bytes(&bytes).is_valid());

    let reader = PresentationReader::open_bytes(&bytes).unwrap();
    let mut actual_rows = Vec::new();
    for index in 0..reader.slide_count() {
        let slide = reader.get_slide(index).unwrap();
        let expected_title = if index == 0 {
            "Items"
        } else {
            "Items (continued)"
        };
        assert_eq!(slide.title.as_deref(), Some(expected_title));

        let table = slide.tables.first().expect("each page has a table");
        assert_eq!(table.rows[0][0].text, "Item");
        actual_rows.extend(
            table
                .rows
                .iter()
                .skip(1)
                .map(|row| (row[0].text.clone(), row[1].text.clone())),
        );
    }
    assert_eq!(actual_rows, expected_rows);
}
