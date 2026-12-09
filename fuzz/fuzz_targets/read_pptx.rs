#![no_main]

use libfuzzer_sys::fuzz_target;
use ppt_rs::oxml::PresentationReader;

fuzz_target!(|data: &[u8]| {
    let Ok(reader) = PresentationReader::open_bytes(data) else {
        return;
    };

    let _ = reader.get_all_slides();
    let _ = reader.sections();
    let _ = reader.comment_authors();
    for slide_index in 0..reader.slide_count() {
        let _ = reader.slide_comments(slide_index);
    }
});
