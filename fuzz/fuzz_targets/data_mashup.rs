//! MS-QDEFF `DataMashup` binary package decoder (`pbi_core::reader::parse_data_mashup`).
//!
//! Invariants: never panics on arbitrary or truncated bytes, oversized lengths,
//! corrupt embedded ZIPs, or zip-slip paths.
#![no_main]

use libfuzzer_sys::fuzz_target;
use pbi_core::container::Limits;
use pbi_core::reader::{
    parse_data_mashup, parse_metadata_section, parse_package_xml, parse_permissions_xml,
};

fuzz_target!(|data: &[u8]| {
    let _ = parse_data_mashup(data, &Limits::default());
    let _ = parse_metadata_section(data);
    let _ = parse_package_xml(data);
    let _ = parse_permissions_xml(data);
});
