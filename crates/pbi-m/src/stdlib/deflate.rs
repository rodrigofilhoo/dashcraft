//! Bounded RFC 1951 raw DEFLATE and RFC 1952 GZip decompressor.
//!
//! Used by `Binary.Decompress` (`Compression.Deflate` / `Compression.GZip`) so
//! `Enter Data` queries (`Table.FromRows(Json.Document(Binary.Decompress(...)))`)
//! and compressed M payloads evaluate offline with strict output-size caps.

use crate::merror::{LimitKind, MError};

const MAX_BITS: usize = 15;

struct BitReader<'a> {
    data: &'a [u8],
    byte_pos: usize,
    bit_buf: u32,
    bit_cnt: u8,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            byte_pos: 0,
            bit_buf: 0,
            bit_cnt: 0,
        }
    }

    fn ensure(&mut self, n: u8) -> Result<(), MError> {
        while self.bit_cnt < n {
            let b = *self.data.get(self.byte_pos).ok_or_else(|| {
                MError::expression("DataFormat.Error: unexpected end of compressed stream.")
            })?;
            self.byte_pos += 1;
            self.bit_buf |= u32::from(b) << self.bit_cnt;
            self.bit_cnt += 8;
        }
        Ok(())
    }

    fn read_bits(&mut self, n: u8) -> Result<u32, MError> {
        if n == 0 {
            return Ok(0);
        }
        self.ensure(n)?;
        let val = self.bit_buf & ((1u32 << n) - 1);
        self.bit_buf >>= n;
        self.bit_cnt -= n;
        Ok(val)
    }

    fn align_byte(&mut self) {
        let drop = self.bit_cnt & 7;
        self.bit_buf >>= drop;
        self.bit_cnt -= drop;
    }

    fn read_u16_le(&mut self) -> Result<u16, MError> {
        self.align_byte();
        let lo = self.read_bits(8)? as u16;
        let hi = self.read_bits(8)? as u16;
        Ok(lo | (hi << 8))
    }

    fn read_bytes(
        &mut self,
        len: usize,
        out: &mut Vec<u8>,
        max_bytes: usize,
    ) -> Result<(), MError> {
        self.align_byte();
        if out.len().saturating_add(len) > max_bytes {
            return Err(MError::limit(LimitKind::Bytes, max_bytes as u64));
        }
        for _ in 0..len {
            let b = self.read_bits(8)? as u8;
            out.push(b);
        }
        Ok(())
    }
}

struct HuffTree {
    counts: [u16; MAX_BITS + 1],
    symbols: Vec<u16>,
}

impl HuffTree {
    fn from_lengths(lengths: &[u8]) -> Result<Self, MError> {
        let mut counts = [0u16; MAX_BITS + 1];
        for &len in lengths {
            let l = usize::from(len);
            if l > MAX_BITS {
                return Err(MError::expression(
                    "DataFormat.Error: invalid Huffman code length.",
                ));
            }
            if l > 0 {
                counts[l] += 1;
            }
        }
        let mut offsets = [0u16; MAX_BITS + 1];
        let mut total = 0u16;
        for bits in 1..=MAX_BITS {
            offsets[bits] = total;
            total = total.saturating_add(counts[bits]);
        }
        let mut symbols = vec![0u16; usize::from(total)];
        for (sym, &len) in lengths.iter().enumerate() {
            let l = usize::from(len);
            if l > 0 {
                let idx = usize::from(offsets[l]);
                offsets[l] += 1;
                if let Some(slot) = symbols.get_mut(idx) {
                    *slot = u16::try_from(sym).unwrap_or(0);
                }
            }
        }
        Ok(Self { counts, symbols })
    }

    fn decode(&self, r: &mut BitReader<'_>) -> Result<u16, MError> {
        let mut code = 0i32;
        let mut first = 0i32;
        let mut index = 0i32;
        for len in 1..=MAX_BITS {
            code |= i32::try_from(r.read_bits(1)?).unwrap_or(0);
            let count = i32::from(self.counts[len]);
            if code - count < first {
                let idx = usize::try_from(index + (code - first))
                    .map_err(|_| MError::expression("DataFormat.Error: invalid Huffman symbol."))?;
                return self.symbols.get(idx).copied().ok_or_else(|| {
                    MError::expression("DataFormat.Error: invalid Huffman symbol.")
                });
            }
            index += count;
            first += count;
            first <<= 1;
            code <<= 1;
        }
        Err(MError::expression(
            "DataFormat.Error: invalid Huffman code.",
        ))
    }
}

fn fixed_trees() -> Result<(HuffTree, HuffTree), MError> {
    let mut lit_lens = [0u8; 288];
    lit_lens[..144].fill(8);
    lit_lens[144..256].fill(9);
    lit_lens[256..280].fill(7);
    lit_lens[280..288].fill(8);
    let dist_lens = [5u8; 32];
    Ok((
        HuffTree::from_lengths(&lit_lens)?,
        HuffTree::from_lengths(&dist_lens)?,
    ))
}

fn dynamic_trees(r: &mut BitReader<'_>) -> Result<(HuffTree, HuffTree), MError> {
    const ORDER: [usize; 19] = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];
    let hlit = usize::try_from(r.read_bits(5)?).unwrap_or(0) + 257;
    let hdist = usize::try_from(r.read_bits(5)?).unwrap_or(0) + 1;
    let hclen = usize::try_from(r.read_bits(4)?).unwrap_or(0) + 4;
    if hlit > 286 || hdist > 30 {
        return Err(MError::expression(
            "DataFormat.Error: invalid dynamic Huffman header.",
        ));
    }
    let mut cl_lens = [0u8; 19];
    for &idx in ORDER.iter().take(hclen) {
        cl_lens[idx] = r.read_bits(3)? as u8;
    }
    let cl_tree = HuffTree::from_lengths(&cl_lens)?;
    let total = hlit + hdist;
    let mut lens = Vec::with_capacity(total);
    while lens.len() < total {
        let sym = cl_tree.decode(r)?;
        match sym {
            0..=15 => lens.push(sym as u8),
            16 => {
                let prev = *lens
                    .last()
                    .ok_or_else(|| MError::expression("DataFormat.Error: invalid repeat code."))?;
                let rep = usize::try_from(r.read_bits(2)?).unwrap_or(0) + 3;
                for _ in 0..rep {
                    if lens.len() < total {
                        lens.push(prev);
                    }
                }
            }
            17 => {
                let rep = usize::try_from(r.read_bits(3)?).unwrap_or(0) + 3;
                for _ in 0..rep {
                    if lens.len() < total {
                        lens.push(0);
                    }
                }
            }
            18 => {
                let rep = usize::try_from(r.read_bits(7)?).unwrap_or(0) + 11;
                for _ in 0..rep {
                    if lens.len() < total {
                        lens.push(0);
                    }
                }
            }
            _ => {
                return Err(MError::expression(
                    "DataFormat.Error: invalid code length symbol.",
                ));
            }
        }
    }
    Ok((
        HuffTree::from_lengths(&lens[..hlit])?,
        HuffTree::from_lengths(&lens[hlit..])?,
    ))
}

fn decode_block_symbols(
    r: &mut BitReader<'_>,
    lit_tree: &HuffTree,
    dist_tree: &HuffTree,
    out: &mut Vec<u8>,
    max_bytes: usize,
) -> Result<(), MError> {
    const LEN_BASE: [u16; 29] = [
        3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115,
        131, 163, 195, 227, 258,
    ];
    const LEN_EXTRA: [u8; 29] = [
        0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
    ];
    const DIST_BASE: [u16; 30] = [
        1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
        2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
    ];
    const DIST_EXTRA: [u8; 30] = [
        0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12,
        13, 13,
    ];

    loop {
        let sym = lit_tree.decode(r)?;
        if sym < 256 {
            if out.len() >= max_bytes {
                return Err(MError::limit(LimitKind::Bytes, max_bytes as u64));
            }
            out.push(sym as u8);
        } else if sym == 256 {
            return Ok(());
        } else {
            let len_idx = usize::from(sym - 257);
            let base_len = *LEN_BASE
                .get(len_idx)
                .ok_or_else(|| MError::expression("DataFormat.Error: invalid length symbol."))?;
            let extra = LEN_EXTRA[len_idx];
            let length = usize::from(base_len) + usize::try_from(r.read_bits(extra)?).unwrap_or(0);

            let dist_sym = usize::from(dist_tree.decode(r)?);
            let base_dist = *DIST_BASE
                .get(dist_sym)
                .ok_or_else(|| MError::expression("DataFormat.Error: invalid distance symbol."))?;
            let d_extra = DIST_EXTRA[dist_sym];
            let distance =
                usize::from(base_dist) + usize::try_from(r.read_bits(d_extra)?).unwrap_or(0);
            if distance == 0 || distance > out.len() {
                return Err(MError::expression(
                    "DataFormat.Error: invalid back-reference distance.",
                ));
            }
            if out.len().saturating_add(length) > max_bytes {
                return Err(MError::limit(LimitKind::Bytes, max_bytes as u64));
            }
            for _ in 0..length {
                let b = out[out.len() - distance];
                out.push(b);
            }
        }
    }
}

/// Decompresses a raw DEFLATE stream (RFC 1951) with a hard output limit.
pub(crate) fn inflate_raw(data: &[u8], max_bytes: u64) -> Result<Vec<u8>, MError> {
    let cap = usize::try_from(max_bytes).unwrap_or(usize::MAX);
    let mut r = BitReader::new(data);
    let mut out = Vec::new();
    loop {
        let bfinal = r.read_bits(1)?;
        let btype = r.read_bits(2)?;
        match btype {
            0 => {
                let len = r.read_u16_le()?;
                let nlen = r.read_u16_le()?;
                if len != !nlen {
                    return Err(MError::expression(
                        "DataFormat.Error: stored block length mismatch.",
                    ));
                }
                r.read_bytes(usize::from(len), &mut out, cap)?;
            }
            1 => {
                let (lit, dist) = fixed_trees()?;
                decode_block_symbols(&mut r, &lit, &dist, &mut out, cap)?;
            }
            2 => {
                let (lit, dist) = dynamic_trees(&mut r)?;
                decode_block_symbols(&mut r, &lit, &dist, &mut out, cap)?;
            }
            _ => {
                return Err(MError::expression(
                    "DataFormat.Error: invalid DEFLATE block type.",
                ));
            }
        }
        if bfinal == 1 {
            break;
        }
    }
    Ok(out)
}

/// Decompresses a GZip stream (RFC 1952) with a hard output limit.
pub(crate) fn inflate_gzip(data: &[u8], max_bytes: u64) -> Result<Vec<u8>, MError> {
    if data.len() < 18 || data[0] != 0x1f || data[1] != 0x8b || data[2] != 8 {
        return Err(MError::expression("DataFormat.Error: invalid GZip header."));
    }
    let flags = data[3];
    let mut pos = 10usize;
    if flags & 0x04 != 0 {
        let xlen = u16::from_le_bytes([
            *data
                .get(pos)
                .ok_or_else(|| MError::expression("DataFormat.Error: truncated GZip."))?,
            *data
                .get(pos + 1)
                .ok_or_else(|| MError::expression("DataFormat.Error: truncated GZip."))?,
        ]);
        pos = pos.saturating_add(2 + usize::from(xlen));
    }
    for flag in [0x08u8, 0x10u8] {
        if flags & flag != 0 {
            while pos < data.len() && data[pos] != 0 {
                pos += 1;
            }
            pos += 1;
        }
    }
    if flags & 0x02 != 0 {
        pos = pos.saturating_add(2);
    }
    if pos + 8 > data.len() {
        return Err(MError::expression(
            "DataFormat.Error: truncated GZip stream.",
        ));
    }
    inflate_raw(&data[pos..data.len() - 8], max_bytes)
}
