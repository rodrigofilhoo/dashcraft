#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(xml) = std::str::from_utf8(data) {
        let _ = pbi_net::connect::connectors::http_odata::parse_odata_metadata(xml);
    }
});
