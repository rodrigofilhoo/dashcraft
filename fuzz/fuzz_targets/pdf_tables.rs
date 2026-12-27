//! `Pdf.Tables` parser fuzz target.
#![no_main]

use libfuzzer_sys::fuzz_target;
use pbi_m::connectors::pdf::parse_pdf_tables;

fuzz_target!(|data: &[u8]| {
    let _ = parse_pdf_tables(data, 10_000);
});
