#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(html) = std::str::from_utf8(data) {
        let _ = pbi_net::connect::connectors::http_odata::parse_html_tables(html);
    }
});
