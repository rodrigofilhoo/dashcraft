//! Legacy Excel (`.xls` CFB/BIFF8 and `.xlsb` BIFF12) parser fuzz target.
#![no_main]

use libfuzzer_sys::fuzz_target;
use pbi_m::connectors::excel_legacy::{parse_xls_biff8, parse_xlsb_biff12};

fuzz_target!(|data: &[u8]| {
    let _ = parse_xls_biff8(data, false, 10_000);
    let _ = parse_xlsb_biff12(data, false, 10_000);
});
