use std::io::{Cursor, Read};

use ppt_rs::api::Presentation;
use ppt_rs::core::validate_package_bytes;
use ppt_rs::generator::SlideContent;
use ppt_rs::oxml::PresentationReader;
use zip::ZipArchive;

#[test]
fn youtube_video_uses_external_relationships_and_no_media_file() {
    let slide = SlideContent::new("Watch")
        .add_youtube("https://youtu.be/Dph6ynRVyUc?t=30")
        .unwrap();
    let bytes = Presentation::with_title("Online video")
        .add_slide(slide)
        .build()
        .unwrap();

    assert!(validate_package_bytes(&bytes).is_valid());
    assert_eq!(
        PresentationReader::open_bytes(&bytes)
            .unwrap()
            .slide_count(),
        1
    );

    let mut archive = ZipArchive::new(Cursor::new(&bytes)).unwrap();
    let mut slide_xml = String::new();
    archive
        .by_name("ppt/slides/slide1.xml")
        .unwrap()
        .read_to_string(&mut slide_xml)
        .unwrap();
    assert!(slide_xml.contains("<a:videoFile r:link="));
    assert!(slide_xml.contains("<p14:media"));
    assert!(slide_xml.contains("r:link=\"rId"));

    let mut rels_xml = String::new();
    archive
        .by_name("ppt/slides/_rels/slide1.xml.rels")
        .unwrap()
        .read_to_string(&mut rels_xml)
        .unwrap();
    assert!(rels_xml.contains("relationships/video"));
    assert!(rels_xml.contains("office/2007/relationships/media"));
    assert_eq!(
        rels_xml
            .matches("Target=\"https://www.youtube.com/embed/Dph6ynRVyUc\" TargetMode=\"External\"")
            .count(),
        2
    );
    assert!(archive
        .file_names().map(|n| n.unwrap())
        .all(|name| name != "ppt/media/media1.mp4"));
    assert!(archive
        .file_names().map(|n| n.unwrap())
        .any(|name| name == "ppt/media/image1.png"));
}

#[test]
fn youtube_video_rejects_non_youtube_urls() {
    let result = SlideContent::new("Watch").add_youtube("https://example.com/video");
    assert!(result.is_err());
}
