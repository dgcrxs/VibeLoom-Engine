//! 最小 `.obj` 校验（docs/72 FR-F5-06 / docs/74 §5.3）：
//! 仅 ASCII 白名单字节集，按行首 token 精确统计 v/vt/vn/f；不做材质/MTL/拓扑语义。
use vibeloom_world::VlimoError;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObjCounts {
    pub v: i64,
    pub vt: i64,
    pub vn: i64,
    pub f: i64,
}

fn is_ascii_allowed(b: u8) -> bool {
    b == 0x09 || b == 0x0A || b == 0x0D || (0x20..=0x7E).contains(&b)
}

fn trim_ascii_bytes(mut s: &[u8]) -> &[u8] {
    while let Some((&f, r)) = s.split_first() {
        if f.is_ascii_whitespace() { s = r; } else { break; }
    }
    while let Some((&l, r)) = s.split_last() {
        if l.is_ascii_whitespace() { s = r; } else { break; }
    }
    s
}

pub fn parse_obj(bytes: &[u8]) -> Result<ObjCounts, VlimoError> {
    if bytes.is_empty() {
        return Err(VlimoError::SchemaInvalid);
    }
    if !bytes.iter().all(|b| is_ascii_allowed(*b)) {
        return Err(VlimoError::SchemaInvalid);
    }
    let mut out = ObjCounts { v: 0, vt: 0, vn: 0, f: 0 };
    for line in bytes.split(|b| *b == b'\n') {
        let line = trim_ascii_bytes(line);
        // 首 token：跳过前导 ASCII 空白，取到下一个空白为止
        let first = line
            .split(|b| b.is_ascii_whitespace())
            .next()
            .unwrap_or(&[]);
        match first {
            b"v" => out.v += 1,
            b"vt" => out.vt += 1,
            b"vn" => out.vn += 1,
            b"f" => out.f += 1,
            _ => {}
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counts_and_ascii_reject() {
        let obj = b"# comment\no f5\nv 0 0 0\nv 1 0 0\nvt 0 0\nvn 0 0 1\nmtllib none.mtl\nusemtl none\nf 1/1/1 2/1/1\n";
        assert_eq!(parse_obj(obj).unwrap(), ObjCounts { v: 2, vt: 1, vn: 1, f: 1 });
        assert_eq!(parse_obj(b"v 0 0 0\x80"), Err(VlimoError::SchemaInvalid));
        assert_eq!(parse_obj(b"v 0 0 0\0"), Err(VlimoError::SchemaInvalid));
        assert_eq!(parse_obj(b""), Err(VlimoError::SchemaInvalid));
    }
}
