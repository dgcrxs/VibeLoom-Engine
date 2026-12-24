//! canonical JSON 字节定义（docs/82 §7.1 / docs/83 §6.1）：
//! 结构字段声明序 = 键序；紧凑单行、无末尾 LF；`canonical_json_line` 追加恰一个 `0x0A`。
//! 本模块全整数/定点，禁浮点与 `serde_json::Value` 决定键序。
use serde::Serialize;
use vibeloom_world::VlimoError;

pub fn canonical_json<T: Serialize>(v: &T) -> Result<String, VlimoError> {
    serde_json::to_string(v).map_err(|_| VlimoError::SchemaInvalid)
}

pub fn canonical_json_line<T: Serialize>(v: &T) -> Result<String, VlimoError> {
    let mut s = canonical_json(v)?;
    s.push('\n');
    Ok(s)
}

/// 规范化断言：解析后 DTO 的 canonical JSON + "\n" 必须逐字节等于原文本（L1-4）。
pub fn assert_canonical_line<T: Serialize>(v: &T, original: &str) -> Result<(), VlimoError> {
    if canonical_json_line(v)? == original {
        Ok(())
    } else {
        Err(VlimoError::SchemaInvalid)
    }
}
