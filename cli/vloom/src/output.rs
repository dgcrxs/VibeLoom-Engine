//! 统一返回体 {ok, code, data, error} + 退出码（docs/26 §3）。
use serde::Serialize;
use serde_json::{json, Value};
use std::process;
use vibeloom_world::VlimoError;

#[derive(Serialize)]
pub struct CliSuccess<T: Serialize> {
    pub ok: bool,
    pub code: String,
    pub data: T,
    pub error: Value,
}

#[derive(Serialize)]
pub struct CliFailure {
    pub ok: bool,
    pub code: String,
    pub data: Value,
    pub error: String,
}

pub fn succeed<T: Serialize>(code: &str, data: T, pretty: bool) -> ! {
    let out = CliSuccess {
        ok: true,
        code: code.to_string(),
        data,
        error: Value::Null,
    };
    print_json(&out, pretty);
    process::exit(0);
}

pub fn fail_with(code: &str, msg: impl Into<String>, exit_code: i32, pretty: bool) -> ! {
    let out = CliFailure {
        ok: false,
        code: code.to_string(),
        data: Value::Null,
        error: msg.into(),
    };
    print_json(&out, pretty);
    eprintln!("{code}");
    process::exit(exit_code);
}

pub fn fail_error(e: VlimoError, pretty: bool) -> ! {
    fail_with(e.code(), e.code(), e.exit_code(), pretty)
}

pub fn fail_data(code: &str, msg: impl Into<String>, data: Value, exit_code: i32, pretty: bool) -> ! {
    let out = json!({ "ok": false, "code": code, "data": data, "error": msg.into() });
    print_json(&out, pretty);
    eprintln!("{code}");
    process::exit(exit_code);
}

fn print_json<T: Serialize>(v: &T, pretty: bool) {
    let text = if pretty {
        serde_json::to_string_pretty(v).unwrap_or_else(|_| "{}".to_string())
    } else {
        serde_json::to_string(v).unwrap_or_else(|_| "{}".to_string())
    };
    println!("{text}");
}
