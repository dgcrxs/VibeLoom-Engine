//! 标准 base64（RFC 4648 字母表 + `=` 填充 + 无换行）与严格解码（A-F5-03）：
//! 长度 %4==0、仅字母表与尾部 `=`、`encode(decode(s)) == s`（重编码等价，一条规则覆盖全部非法输入）。
//! 自研实现，零新增第三方依赖（docs/73 §2.2）。
use vibeloom_world::VlimoError;

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(((bytes.len() + 2) / 3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(ALPHABET[((n >> 18) & 63) as usize] as char);
        out.push(ALPHABET[((n >> 12) & 63) as usize] as char);
        out.push(
            if chunk.len() > 1 {
                ALPHABET[((n >> 6) & 63) as usize] as char
            } else {
                '='
            },
        );
        out.push(
            if chunk.len() > 2 {
                ALPHABET[(n & 63) as usize] as char
            } else {
                '='
            },
        );
    }
    out
}

fn decode_char(b: u8) -> Result<u32, VlimoError> {
    let v = match b {
        b'A'..=b'Z' => b - b'A',
        b'a'..=b'z' => b - b'a' + 26,
        b'0'..=b'9' => b - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        _ => return Err(VlimoError::SchemaInvalid),
    };
    Ok(v as u32)
}

pub fn decode_strict(s: &str) -> Result<Vec<u8>, VlimoError> {
    let b = s.as_bytes();
    if b.len() % 4 != 0 {
        return Err(VlimoError::SchemaInvalid);
    }
    let mut out = Vec::with_capacity((b.len() / 4) * 3);
    for chunk in b.chunks_exact(4) {
        let mut vals = [0u32; 4];
        let mut pad = 0usize;
        for i in 0..4 {
            if chunk[i] == b'=' {
                if i < 2 {
                    return Err(VlimoError::SchemaInvalid);
                }
                pad += 1;
            } else {
                if pad > 0 {
                    return Err(VlimoError::SchemaInvalid);
                }
                vals[i] = decode_char(chunk[i])?;
            }
        }
        let n = (vals[0] << 18) | (vals[1] << 12) | (vals[2] << 6) | vals[3];
        out.push((n >> 16) as u8);
        if pad < 2 {
            out.push((n >> 8) as u8);
        }
        if pad < 1 {
            out.push(n as u8);
        }
    }
    if encode(&out) != s {
        return Err(VlimoError::SchemaInvalid);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vectors_and_strictness() {
        for (raw, enc) in [
            (b"".as_slice(), ""),
            (b"f", "Zg=="),
            (b"fo", "Zm8="),
            (b"foo", "Zm9v"),
            (b"foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(encode(raw), enc);
            assert_eq!(decode_strict(enc).unwrap(), raw);
        }
        for bad in ["Zg=", "Zg===", "Zm9v\n", "Zm-v", "Zg=A", "Zh==", "===="] {
            assert_eq!(decode_strict(bad), Err(VlimoError::SchemaInvalid), "bad: {bad:?}");
        }
        // 非规范尾位：'Zg==' 合法，'Zh==' 解码也是 b'f' 但重编码不等 → 拒（已含于上表）
    }
}
