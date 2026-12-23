//! 最小 `.png` 容器校验（docs/72 FR-F5-07 / docs/74 §5.4）：
//! 8B 签名 + 逐 chunk CRC32 + 首 chunk=IHDR + 必含 IDAT/IEND + IEND 后无尾随字节
//! + IHDR 字段合法范围；**不解压像素、不做 zlib 校验**（INV-F5-15 / A-F5-24）。
use crate::limits::{PNG_MAX_CHUNKS, PNG_MAX_DIM, PNG_MIN_DIM, PNG_SIGNATURE};
use vibeloom_world::VlimoError;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PngCounts {
    pub width: i64,
    pub height: i64,
    pub bit_depth: i64,
    pub color_type: i64,
    pub compression: i64,
    pub filter: i64,
    pub interlace: i64,
    pub chunks: i64,
}

/// IEEE 802.3 反射 CRC32（多项式 0xEDB88320，初值/终值 0xFFFFFFFF），与 Python `zlib.crc32` 同口径。
pub fn crc32(bytes: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in bytes {
        crc ^= b as u32;
        for _ in 0..8 {
            if crc & 1 != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

fn parse_ihdr(data: &[u8]) -> Result<PngCounts, VlimoError> {
    if data.len() != 13 {
        return Err(VlimoError::SchemaInvalid);
    }
    let width = u32::from_be_bytes([data[0], data[1], data[2], data[3]]) as i64;
    let height = u32::from_be_bytes([data[4], data[5], data[6], data[7]]) as i64;
    let bit_depth = data[8] as i64;
    let color_type = data[9] as i64;
    let compression = data[10] as i64;
    let filter = data[11] as i64;
    let interlace = data[12] as i64;
    if !(PNG_MIN_DIM..=PNG_MAX_DIM).contains(&width)
        || !(PNG_MIN_DIM..=PNG_MAX_DIM).contains(&height)
        || !matches!(bit_depth, 1 | 2 | 4 | 8 | 16)
        || !matches!(color_type, 0 | 2 | 3 | 4 | 6)
        || compression != 0
        || filter != 0
        || !matches!(interlace, 0 | 1)
    {
        return Err(VlimoError::SchemaInvalid);
    }
    Ok(PngCounts {
        width,
        height,
        bit_depth,
        color_type,
        compression,
        filter,
        interlace,
        chunks: 0,
    })
}

pub fn parse_png(bytes: &[u8]) -> Result<PngCounts, VlimoError> {
    if bytes.len() < PNG_SIGNATURE.len() || &bytes[0..8] != PNG_SIGNATURE {
        return Err(VlimoError::SchemaInvalid);
    }
    let mut pos = 8usize;
    let mut chunks = 0usize;
    let mut has_idat = false;
    let mut counts: Option<PngCounts> = None;
    loop {
        if pos == bytes.len() {
            return Err(VlimoError::SchemaInvalid);
        }
        if bytes.len() - pos < 12 {
            return Err(VlimoError::SchemaInvalid);
        }
        let len = u32::from_be_bytes([bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]]) as usize;
        let ctype = &bytes[pos + 4..pos + 8];
        let data_start = pos + 8;
        let data_end = data_start.checked_add(len).ok_or(VlimoError::SchemaInvalid)?;
        let crc_end = data_end.checked_add(4).ok_or(VlimoError::SchemaInvalid)?;
        if crc_end > bytes.len() {
            return Err(VlimoError::SchemaInvalid);
        }
        let expected_crc = u32::from_be_bytes([
            bytes[data_end],
            bytes[data_end + 1],
            bytes[data_end + 2],
            bytes[data_end + 3],
        ]);
        if crc32(&bytes[pos + 4..data_end]) != expected_crc {
            return Err(VlimoError::SchemaInvalid);
        }
        chunks += 1;
        if chunks > PNG_MAX_CHUNKS {
            return Err(VlimoError::BudgetExceeded);
        }
        if chunks == 1 {
            if ctype != b"IHDR" {
                return Err(VlimoError::SchemaInvalid);
            }
            counts = Some(parse_ihdr(&bytes[data_start..data_end])?);
        } else if ctype == b"IHDR" {
            return Err(VlimoError::SchemaInvalid);
        }
        if ctype == b"IDAT" {
            has_idat = true;
        }
        if ctype == b"IEND" {
            if len != 0 {
                return Err(VlimoError::SchemaInvalid);
            }
            pos = crc_end;
            if pos != bytes.len() {
                return Err(VlimoError::SchemaInvalid);
            }
            break;
        }
        pos = crc_end;
    }
    if !has_idat {
        return Err(VlimoError::SchemaInvalid);
    }
    let mut out = counts.ok_or(VlimoError::SchemaInvalid)?;
    out.chunks = chunks as i64;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    pub fn sample_png() -> Vec<u8> {
        let mut out = PNG_SIGNATURE.to_vec();
        let ihdr: [u8; 13] = [0, 0, 0, 1, 0, 0, 0, 1, 8, 0, 0, 0, 0];
        let idat: [u8; 10] = [0x78, 0x01, 0x01, 0x00, 0x00, 0xFF, 0xFF, 0x03, 0x00, 0x0A];
        for (t, d) in [(b"IHDR".as_slice(), ihdr.as_slice()), (b"IDAT".as_slice(), idat.as_slice()), (b"IEND".as_slice(), &[][..])] {
            out.extend_from_slice(&(d.len() as u32).to_be_bytes());
            out.extend_from_slice(t);
            out.extend_from_slice(d);
            out.extend_from_slice(&crc32(&[t, d].concat()).to_be_bytes());
        }
        out
    }
    #[test]
    fn crc32_matches_zlib_vector() {
        assert_eq!(crc32(b""), 0);
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b"IHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x00\x00\x00\x00"), 0x3A7E_9B55);
    }
    #[test]
    fn png_valid_and_corruptions() {
        let v = sample_png();
        assert_eq!(v.len(), 67);
        assert_eq!(parse_png(&v).unwrap(), PngCounts {
            width: 1, height: 1, bit_depth: 8, color_type: 0, compression: 0, filter: 0, interlace: 0, chunks: 3,
        });
        let mut crc_bad = v.clone();
        crc_bad[29] ^= 0xff;
        assert_eq!(parse_png(&crc_bad), Err(VlimoError::SchemaInvalid));
        let mut trailing = v.clone();
        trailing.push(0);
        assert_eq!(parse_png(&trailing), Err(VlimoError::SchemaInvalid));
        let mut trunc = v.clone();
        trunc.truncate(66);
        assert_eq!(parse_png(&trunc), Err(VlimoError::SchemaInvalid));
        let mut no_iend = v.clone();
        no_iend.truncate(55);
        assert_eq!(parse_png(&no_iend), Err(VlimoError::SchemaInvalid));
    }
}
