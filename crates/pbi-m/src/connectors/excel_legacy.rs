//! Pure-Rust readers for legacy `.xls` (OLE2/CFB + BIFF8) and `.xlsb` (ZIP + BIFF12)
//! Excel workbooks.

use std::collections::HashSet;
use std::io::{Cursor, Read as _};
use std::sync::Arc;

use crate::merror::MError;
use crate::value::{Lazy, TableValue, Value};

const CFB_MAGIC: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
const MAX_STREAM_BYTES: usize = 64 * 1024 * 1024;
const MAX_XLSB_ENTRIES: usize = 2048;
const MAX_BIFF_RECORDS: usize = 2_000_000;
const ENDOFCHAIN: u32 = 0xFFFF_FFFE;
const FREESECT: u32 = 0xFFFF_FFFF;

/// One navigation item produced by an Excel workbook reader.
#[derive(Debug, Clone)]
pub struct ExcelNavItem {
    pub name: String,
    pub item: String,
    pub kind: &'static str,
    pub hidden: bool,
    pub table: TableValue,
}

fn make_grid_table(
    grid: Vec<Vec<Value>>,
    use_headers: bool,
    max_rows: usize,
) -> Result<TableValue, MError> {
    if grid.is_empty() {
        return TableValue::from_rows(Vec::new(), Vec::new());
    }
    let width = grid.iter().map(Vec::len).max().unwrap_or(0);
    if width == 0 {
        return TableValue::from_rows(Vec::new(), Vec::new());
    }

    let mut data_start = 0usize;
    let col_names: Vec<Arc<str>> = if use_headers {
        data_start = 1;
        (0..width)
            .map(|c| {
                let raw = grid[0]
                    .get(c)
                    .and_then(|v| match v {
                        Value::Text(s) => Some(s.to_string()),
                        Value::Number(n) => Some(format!("{n}")),
                        _ => None,
                    })
                    .unwrap_or_default();
                let name = if raw.trim().is_empty() {
                    format!("Column{}", c + 1)
                } else {
                    raw
                };
                Arc::<str>::from(name)
            })
            .collect()
    } else {
        (0..width)
            .map(|c| Arc::<str>::from(format!("Column{}", c + 1)))
            .collect()
    };

    let mut rows = Vec::new();
    for row in grid.into_iter().skip(data_start).take(max_rows) {
        let mut cells = Vec::with_capacity(width);
        for c in 0..width {
            cells.push(Lazy::Value(row.get(c).cloned().unwrap_or(Value::Null)));
        }
        rows.push(cells);
    }
    TableValue::from_rows(col_names, rows)
}

fn u16_le(b: &[u8], off: usize) -> Option<u16> {
    let s = b.get(off..off.checked_add(2)?)?;
    Some(u16::from_le_bytes([s[0], s[1]]))
}

fn u32_le(b: &[u8], off: usize) -> Option<u32> {
    let s = b.get(off..off.checked_add(4)?)?;
    Some(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn i32_le(b: &[u8], off: usize) -> Option<i32> {
    let s = b.get(off..off.checked_add(4)?)?;
    Some(i32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn f64_le(b: &[u8], off: usize) -> Option<f64> {
    let s = b.get(off..off.checked_add(8)?)?;
    Some(f64::from_le_bytes([
        s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7],
    ]))
}

fn err_fmt(msg: &str) -> MError {
    MError::expression(format!("DataFormat.Error: {msg}"))
}

// ---------------------------------------------------------------------------
// OLE2 / CFB + BIFF8 (.xls)
// ---------------------------------------------------------------------------

fn read_cfb_sector(bytes: &[u8], sector_size: usize, sec_id: u32) -> Option<&[u8]> {
    let idx = usize::try_from(sec_id).ok()?;
    let off = 512usize.checked_add(idx.checked_mul(sector_size)?)?;
    let end = off.checked_add(sector_size)?;
    bytes.get(off..end)
}

fn read_cfb_chain(
    bytes: &[u8],
    fat: &[u32],
    sector_size: usize,
    start: u32,
    max_bytes: usize,
) -> Result<Vec<u8>, MError> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut cur = start;
    while cur != ENDOFCHAIN && cur != FREESECT {
        if !seen.insert(cur) {
            return Err(err_fmt("corrupt OLE2 sector chain (cycle detected)."));
        }
        let sec = read_cfb_sector(bytes, sector_size, cur)
            .ok_or_else(|| err_fmt("OLE2 sector out of bounds."))?;
        if out.len().saturating_add(sec.len()) > max_bytes {
            return Err(err_fmt("OLE2 stream exceeds size limit."));
        }
        out.extend_from_slice(sec);
        cur = *fat.get(cur as usize).unwrap_or(&ENDOFCHAIN);
    }
    Ok(out)
}

fn extract_cfb_workbook_stream(bytes: &[u8]) -> Result<Vec<u8>, MError> {
    if bytes.len() < 512 || !bytes.starts_with(&CFB_MAGIC) {
        return Err(err_fmt("not a valid OLE2 Compound File (.xls)."));
    }
    let sector_shift = u16_le(bytes, 30).ok_or_else(|| err_fmt("truncated CFB header."))?;
    if !(7..=16).contains(&sector_shift) {
        return Err(err_fmt("invalid CFB sector shift."));
    }
    let sector_size = 1usize << sector_shift;
    let dir_start = u32_le(bytes, 48).ok_or_else(|| err_fmt("truncated CFB header."))?;
    let mini_cutoff = u32_le(bytes, 56).unwrap_or(4096);
    let mini_fat_start = u32_le(bytes, 60).unwrap_or(ENDOFCHAIN);

    // Build FAT from DIFAT (first 109 entries at offset 76).
    let mut fat = Vec::new();
    for i in 0..109 {
        let Some(sec_id) = u32_le(bytes, 76 + i * 4) else {
            break;
        };
        if sec_id == FREESECT || sec_id == ENDOFCHAIN {
            continue;
        }
        let sec = read_cfb_sector(bytes, sector_size, sec_id)
            .ok_or_else(|| err_fmt("CFB FAT sector out of bounds."))?;
        for chunk in sec.as_chunks::<4>().0 {
            fat.push(u32::from_le_bytes(*chunk));
        }
    }

    let dir_bytes = read_cfb_chain(bytes, &fat, sector_size, dir_start, 8 * 1024 * 1024)?;
    let mut root_start = ENDOFCHAIN;
    let mut target_entry: Option<(u32, usize)> = None;

    for entry in dir_bytes.as_chunks::<128>().0 {
        let name_len = u16_le(entry, 64).unwrap_or(0) as usize;
        let obj_type = entry[66];
        let start_sec = u32_le(entry, 116).unwrap_or(ENDOFCHAIN);
        let size = u32_le(entry, 120).unwrap_or(0) as usize;

        if obj_type == 5 {
            root_start = start_sec;
            continue;
        }
        if obj_type != 2 || !(2..=64).contains(&name_len) {
            continue;
        }
        let utf16: Vec<u16> = entry[..name_len - 2]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .collect();
        let name = String::from_utf16_lossy(&utf16);
        if name.eq_ignore_ascii_case("Workbook") || name.eq_ignore_ascii_case("Book") {
            target_entry = Some((start_sec, size));
            break;
        }
    }

    let (start_sec, size) =
        target_entry.ok_or_else(|| err_fmt("missing Workbook stream in .xls file."))?;
    if size > MAX_STREAM_BYTES {
        return Err(err_fmt(".xls Workbook stream exceeds size limit."));
    }

    if size < mini_cutoff as usize && root_start != ENDOFCHAIN && mini_fat_start != ENDOFCHAIN {
        let mini_stream = read_cfb_chain(bytes, &fat, sector_size, root_start, MAX_STREAM_BYTES)?;
        let mini_fat_raw =
            read_cfb_chain(bytes, &fat, sector_size, mini_fat_start, 4 * 1024 * 1024)?;
        let mini_fat: Vec<u32> = mini_fat_raw
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| u32::from_le_bytes(*c))
            .collect();
        let mut out = Vec::with_capacity(size);
        let mut cur = start_sec;
        let mut seen = HashSet::new();
        while cur != ENDOFCHAIN && cur != FREESECT && out.len() < size {
            if !seen.insert(cur) {
                return Err(err_fmt("corrupt MiniFAT chain."));
            }
            let off = (cur as usize).saturating_mul(64);
            let slice = mini_stream
                .get(off..off + 64)
                .ok_or_else(|| err_fmt("MiniFAT sector out of bounds."))?;
            let need = (size - out.len()).min(64);
            out.extend_from_slice(&slice[..need]);
            cur = *mini_fat.get(cur as usize).unwrap_or(&ENDOFCHAIN);
        }
        return Ok(out);
    }

    let mut data = read_cfb_chain(bytes, &fat, sector_size, start_sec, MAX_STREAM_BYTES)?;
    data.truncate(size);
    Ok(data)
}

fn decode_rk(rk: u32) -> f64 {
    let div100 = (rk & 1) != 0;
    let is_int = (rk & 2) != 0;
    let mut val = if is_int {
        f64::from((rk as i32) >> 2)
    } else {
        let bits = u64::from(rk & 0xFFFF_FFFC) << 32;
        f64::from_bits(bits)
    };
    if div100 {
        val /= 100.0;
    }
    val
}

fn read_biff8_unicode_str(data: &[u8], off: &mut usize, len_is_u16: bool) -> Option<String> {
    let count = if len_is_u16 {
        let v = u16_le(data, *off)? as usize;
        *off += 2;
        v
    } else {
        let v = *data.get(*off)? as usize;
        *off += 1;
        v
    };
    let flags = *data.get(*off)?;
    *off += 1;
    let is_utf16 = (flags & 0x01) != 0;
    let has_ext = (flags & 0x04) != 0;
    let has_rich = (flags & 0x08) != 0;
    let rich_runs = if has_rich {
        let r = u16_le(data, *off)? as usize;
        *off += 2;
        r
    } else {
        0
    };
    let ext_len = if has_ext {
        let e = u32_le(data, *off)? as usize;
        *off += 4;
        e
    } else {
        0
    };

    let s = if is_utf16 {
        let byte_len = count.checked_mul(2)?;
        let raw = data.get(*off..off.checked_add(byte_len)?)?;
        *off += byte_len;
        let units: Vec<u16> = raw
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .collect();
        String::from_utf16_lossy(&units)
    } else {
        let raw = data.get(*off..off.checked_add(count)?)?;
        *off += count;
        raw.iter().map(|&b| b as char).collect()
    };
    *off = off.saturating_add(rich_runs * 4 + ext_len);
    Some(s)
}

/// Parses a legacy `.xls` (OLE2/CFB + BIFF8) workbook into Excel navigation items.
pub fn parse_xls_biff8(
    bytes: &[u8],
    use_headers: bool,
    max_rows: usize,
) -> Result<Vec<ExcelNavItem>, MError> {
    let stream = extract_cfb_workbook_stream(bytes)?;
    let mut records: Vec<(u16, Vec<u8>)> = Vec::new();
    let mut pos = 0usize;
    while pos + 4 <= stream.len() && records.len() < MAX_BIFF_RECORDS {
        let rec_id = u16_le(&stream, pos).unwrap_or(0);
        let len = u16_le(&stream, pos + 2).unwrap_or(0) as usize;
        pos += 4;
        let end = pos.saturating_add(len).min(stream.len());
        let payload = stream[pos..end].to_vec();
        pos = end;
        if rec_id == 0x003C {
            // CONTINUE appends to previous record
            if let Some(prev) = records.last_mut() {
                prev.1.extend_from_slice(&payload);
            }
        } else {
            records.push((rec_id, payload));
        }
    }

    let mut sst: Vec<String> = Vec::new();
    let mut sheets: Vec<(usize, String, bool)> = Vec::new();

    for (rec_id, data) in &records {
        match *rec_id {
            // BOUNDSHEET (0x0085)
            0x0085 => {
                if data.len() >= 8 {
                    let offset = u32_le(data, 0).unwrap_or(0) as usize;
                    let grbit = u16_le(data, 4).unwrap_or(0);
                    let hidden = (grbit & 0x03) != 0;
                    let sheet_type = (grbit >> 8) & 0xFF;
                    if sheet_type == 0 {
                        let mut p = 6usize;
                        if let Some(name) = read_biff8_unicode_str(data, &mut p, false) {
                            sheets.push((offset, name, hidden));
                        }
                    }
                }
            }
            // SST (0x00FC)
            0x00FC if data.len() >= 8 => {
                let total_unique = u32_le(data, 4).unwrap_or(0) as usize;
                let mut p = 8usize;
                for _ in 0..total_unique.min(500_000) {
                    let Some(s) = read_biff8_unicode_str(data, &mut p, true) else {
                        break;
                    };
                    sst.push(s);
                }
            }
            _ => {}
        }
    }

    // Parse each worksheet's BOF..EOF block by scanning stream offsets.
    let mut nav = Vec::with_capacity(sheets.len());
    for (start_off, name, hidden) in sheets {
        let mut grid: Vec<Vec<Value>> = Vec::new();
        let mut p = start_off;
        let mut in_sheet = false;
        let mut count = 0usize;

        while p + 4 <= stream.len() && count < MAX_BIFF_RECORDS {
            count += 1;
            let rec_id = u16_le(&stream, p).unwrap_or(0);
            let len = u16_le(&stream, p + 2).unwrap_or(0) as usize;
            p += 4;
            let end = p.saturating_add(len).min(stream.len());
            let data = &stream[p..end];
            p = end;

            if rec_id == 0x0809 {
                in_sheet = true;
                continue;
            }
            if !in_sheet {
                continue;
            }
            if rec_id == 0x000A {
                // EOF
                break;
            }

            let set_cell = |grid: &mut Vec<Vec<Value>>, row: usize, col: usize, val: Value| {
                if row > max_rows + 1 || col > 16_384 {
                    return;
                }
                if grid.len() <= row {
                    grid.resize_with(row + 1, Vec::new);
                }
                if grid[row].len() <= col {
                    grid[row].resize(col + 1, Value::Null);
                }
                grid[row][col] = val;
            };

            match rec_id {
                // LABELSST (0x00FD)
                0x00FD if data.len() >= 10 => {
                    let r = u16_le(data, 0).unwrap_or(0) as usize;
                    let c = u16_le(data, 2).unwrap_or(0) as usize;
                    let isst = u32_le(data, 6).unwrap_or(0) as usize;
                    if let Some(s) = sst.get(isst) {
                        set_cell(&mut grid, r, c, Value::text(s.as_str()));
                    }
                }
                // LABEL (0x0204)
                0x0204 if data.len() >= 8 => {
                    let r = u16_le(data, 0).unwrap_or(0) as usize;
                    let c = u16_le(data, 2).unwrap_or(0) as usize;
                    let mut off = 6usize;
                    if let Some(s) = read_biff8_unicode_str(data, &mut off, true) {
                        set_cell(&mut grid, r, c, Value::text(s));
                    }
                }
                // NUMBER (0x0203)
                0x0203 if data.len() >= 14 => {
                    let r = u16_le(data, 0).unwrap_or(0) as usize;
                    let c = u16_le(data, 2).unwrap_or(0) as usize;
                    if let Some(n) = f64_le(data, 6) {
                        set_cell(&mut grid, r, c, Value::Number(n));
                    }
                }
                // RK (0x027E)
                0x027E if data.len() >= 10 => {
                    let r = u16_le(data, 0).unwrap_or(0) as usize;
                    let c = u16_le(data, 2).unwrap_or(0) as usize;
                    if let Some(rk) = u32_le(data, 6) {
                        set_cell(&mut grid, r, c, Value::Number(decode_rk(rk)));
                    }
                }
                // MULRK (0x00BD)
                0x00BD if data.len() >= 10 => {
                    let r = u16_le(data, 0).unwrap_or(0) as usize;
                    let c_first = u16_le(data, 2).unwrap_or(0) as usize;
                    let mut off = 4usize;
                    let mut c = c_first;
                    while off + 6 <= data.len().saturating_sub(2) {
                        if let Some(rk) = u32_le(data, off + 2) {
                            set_cell(&mut grid, r, c, Value::Number(decode_rk(rk)));
                        }
                        off += 6;
                        c += 1;
                    }
                }
                // BOOLERR (0x0205)
                0x0205 if data.len() >= 8 => {
                    let r = u16_le(data, 0).unwrap_or(0) as usize;
                    let c = u16_le(data, 2).unwrap_or(0) as usize;
                    let val = data[6];
                    let is_err = data[7] != 0;
                    if !is_err {
                        set_cell(&mut grid, r, c, Value::Logical(val != 0));
                    }
                }
                _ => {}
            }
        }

        let table = make_grid_table(grid, use_headers, max_rows)?;
        nav.push(ExcelNavItem {
            name: name.clone(),
            item: name,
            kind: "Sheet",
            hidden,
            table,
        });
    }

    Ok(nav)
}

// ---------------------------------------------------------------------------
// BIFF12 (.xlsb)
// ---------------------------------------------------------------------------

fn read_biff12_id(data: &[u8], pos: &mut usize) -> Option<u32> {
    let b0 = *data.get(*pos)?;
    *pos += 1;
    let mut val = u32::from(b0 & 0x7F);
    if (b0 & 0x80) != 0 {
        let b1 = *data.get(*pos)?;
        *pos += 1;
        val |= u32::from(b1 & 0x7F) << 7;
    }
    Some(val)
}

fn read_biff12_len(data: &[u8], pos: &mut usize) -> Option<usize> {
    let mut val = 0usize;
    for shift in [0, 7, 14, 21] {
        let b = *data.get(*pos)?;
        *pos += 1;
        val |= usize::from(b & 0x7F) << shift;
        if (b & 0x80) == 0 {
            return Some(val);
        }
    }
    Some(val)
}

fn read_biff12_xlwidestring(data: &[u8], pos: &mut usize) -> Option<String> {
    let chars = u32_le(data, *pos)? as usize;
    *pos += 4;
    if chars == 0xFFFF_FFFF {
        return None;
    }
    let byte_len = chars.checked_mul(2)?;
    let raw = data.get(*pos..pos.checked_add(byte_len)?)?;
    *pos += byte_len;
    let units: Vec<u16> = raw
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes(*c))
        .collect();
    Some(String::from_utf16_lossy(&units))
}

fn read_zip_bin_opt<R: std::io::Read + std::io::Seek>(
    archive: &mut zip::ZipArchive<R>,
    name: &str,
) -> Result<Option<Vec<u8>>, MError> {
    let mut file = match archive.by_name(name) {
        Ok(f) => f,
        Err(zip::result::ZipError::FileNotFound) => return Ok(None),
        Err(e) => return Err(err_fmt(&e.to_string())),
    };
    if file.size() > MAX_STREAM_BYTES as u64 {
        return Err(err_fmt(".xlsb entry exceeds size limit."));
    }
    let mut buf = Vec::new();
    (&mut file)
        .take((MAX_STREAM_BYTES + 1) as u64)
        .read_to_end(&mut buf)
        .map_err(|e| err_fmt(&e.to_string()))?;
    if buf.len() > MAX_STREAM_BYTES {
        return Err(err_fmt(".xlsb entry exceeds size limit."));
    }
    Ok(Some(buf))
}

/// Parses an OOXML Binary `.xlsb` (ZIP + BIFF12) workbook into Excel navigation items.
pub fn parse_xlsb_biff12(
    bytes: &[u8],
    use_headers: bool,
    max_rows: usize,
) -> Result<Vec<ExcelNavItem>, MError> {
    let mut archive =
        zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| err_fmt(&e.to_string()))?;
    if archive.len() > MAX_XLSB_ENTRIES {
        return Err(err_fmt(".xlsb archive has too many entries."));
    }

    // Shared strings (BrtSSTItem = 0x0013)
    let mut sst = Vec::new();
    if let Some(sst_bin) = read_zip_bin_opt(&mut archive, "xl/sharedStrings.bin")? {
        let mut pos = 0usize;
        while pos < sst_bin.len() && sst.len() < 500_000 {
            let Some(rec_id) = read_biff12_id(&sst_bin, &mut pos) else {
                break;
            };
            let Some(len) = read_biff12_len(&sst_bin, &mut pos) else {
                break;
            };
            let end = pos.saturating_add(len).min(sst_bin.len());
            let rec = &sst_bin[pos..end];
            pos = end;
            if rec_id == 0x0013 && !rec.is_empty() {
                let mut off = 1usize; // flags byte
                if let Some(s) = read_biff12_xlwidestring(rec, &mut off) {
                    sst.push(s);
                }
            }
        }
    }

    // Workbook sheets (BrtBundleSh = 0x009C)
    let wb_bin = read_zip_bin_opt(&mut archive, "xl/workbook.bin")?
        .ok_or_else(|| err_fmt("missing xl/workbook.bin in .xlsb archive."))?;
    let mut sheets: Vec<(String, bool)> = Vec::new();
    let mut pos = 0usize;
    while pos < wb_bin.len() && sheets.len() < 1024 {
        let Some(rec_id) = read_biff12_id(&wb_bin, &mut pos) else {
            break;
        };
        let Some(len) = read_biff12_len(&wb_bin, &mut pos) else {
            break;
        };
        let end = pos.saturating_add(len).min(wb_bin.len());
        let rec = &wb_bin[pos..end];
        pos = end;
        if rec_id == 0x009C && rec.len() >= 12 {
            let hs_state = u32_le(rec, 0).unwrap_or(0);
            let hidden = hs_state != 0;
            let mut off = 8usize;
            if let Some(_rel_id) = read_biff12_xlwidestring(rec, &mut off)
                && let Some(name) = read_biff12_xlwidestring(rec, &mut off)
            {
                sheets.push((name, hidden));
            }
        }
    }

    let mut nav = Vec::with_capacity(sheets.len());
    for (idx, (name, hidden)) in sheets.into_iter().enumerate() {
        let sheet_path = format!("xl/worksheets/sheet{}.bin", idx + 1);
        let mut grid: Vec<Vec<Value>> = Vec::new();
        if let Some(sh_bin) = read_zip_bin_opt(&mut archive, &sheet_path)? {
            let mut pos = 0usize;
            let mut cur_row = 0usize;
            let mut count = 0usize;
            while pos < sh_bin.len() && count < MAX_BIFF_RECORDS {
                count += 1;
                let Some(rec_id) = read_biff12_id(&sh_bin, &mut pos) else {
                    break;
                };
                let Some(len) = read_biff12_len(&sh_bin, &mut pos) else {
                    break;
                };
                let end = pos.saturating_add(len).min(sh_bin.len());
                let rec = &sh_bin[pos..end];
                pos = end;

                let set_cell = |grid: &mut Vec<Vec<Value>>, row: usize, col: usize, val: Value| {
                    if row > max_rows + 1 || col > 16_384 {
                        return;
                    }
                    if grid.len() <= row {
                        grid.resize_with(row + 1, Vec::new);
                    }
                    if grid[row].len() <= col {
                        grid[row].resize(col + 1, Value::Null);
                    }
                    grid[row][col] = val;
                };

                match rec_id {
                    // BrtRowHdr (0x0000)
                    0x0000 if rec.len() >= 4 => {
                        cur_row = i32_le(rec, 0).unwrap_or(0).max(0) as usize;
                    }
                    // BrtCellRk (0x0002)
                    0x0002 if rec.len() >= 12 => {
                        let col = u32_le(rec, 0).unwrap_or(0) as usize;
                        let rk = u32_le(rec, 8).unwrap_or(0);
                        set_cell(&mut grid, cur_row, col, Value::Number(decode_rk(rk)));
                    }
                    // BrtCellBool (0x0004)
                    0x0004 if rec.len() >= 9 => {
                        let col = u32_le(rec, 0).unwrap_or(0) as usize;
                        set_cell(&mut grid, cur_row, col, Value::Logical(rec[8] != 0));
                    }
                    // BrtCellReal (0x0005)
                    0x0005 if rec.len() >= 16 => {
                        let col = u32_le(rec, 0).unwrap_or(0) as usize;
                        if let Some(n) = f64_le(rec, 8) {
                            set_cell(&mut grid, cur_row, col, Value::Number(n));
                        }
                    }
                    // BrtCellSt (0x0006)
                    0x0006 if rec.len() >= 12 => {
                        let col = u32_le(rec, 0).unwrap_or(0) as usize;
                        let mut off = 8usize;
                        if let Some(s) = read_biff12_xlwidestring(rec, &mut off) {
                            set_cell(&mut grid, cur_row, col, Value::text(s));
                        }
                    }
                    // BrtCellIsst (0x0007)
                    0x0007 if rec.len() >= 12 => {
                        let col = u32_le(rec, 0).unwrap_or(0) as usize;
                        let isst = u32_le(rec, 8).unwrap_or(0) as usize;
                        if let Some(s) = sst.get(isst) {
                            set_cell(&mut grid, cur_row, col, Value::text(s.as_str()));
                        }
                    }
                    _ => {}
                }
            }
        }
        let table = make_grid_table(grid, use_headers, max_rows)?;
        nav.push(ExcelNavItem {
            name: name.clone(),
            item: name,
            kind: "Sheet",
            hidden,
            table,
        });
    }
    Ok(nav)
}
