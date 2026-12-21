//! 内核错误码（v0.1 十六项 + P2 追加 disc 17），显式 discriminant 一次性锁定（docs/23 §2.7, docs/26 §3.3, docs/42 §2.2）。
use crate::codec::LeU32;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[repr(u32)]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Error, Serialize, Deserialize)]
pub enum VlimoError {
    #[error("ERR_SCHEMA_INVALID")]
    SchemaInvalid = 0,
    #[error("ERR_NODE_TYPE_UNKNOWN")]
    NodeTypeUnknown = 1,
    #[error("ERR_NODE_NOT_FOUND")]
    NodeNotFound = 2,
    #[error("ERR_PARAM_TYPE")]
    ParamType = 3,
    #[error("ERR_CYCLE_DETECTED")]
    CycleDetected = 4,
    #[error("ERR_TICKS_INVALID")]
    TicksInvalid = 5,
    #[error("BUDGET_EXCEEDED")]
    BudgetExceeded = 6,
    #[error("BUDGET_QUEUED")]
    BudgetQueued = 7,
    #[error("VALIDATE_FAIL")]
    ValidateFail = 8,
    #[error("RESTORE_FAIL")]
    RestoreFail = 9,
    #[error("HASH_MISMATCH")]
    HashMismatch = 10,
    #[error("ABI_VERSION_MISMATCH")]
    AbiVersionMismatch = 11,
    #[error("PERSIST_FAIL")]
    PersistFail = 12,
    #[error("MODULE_REJECTED")]
    ModuleRejected = 13,
    #[error("EVAL_ERROR")]
    EvalError = 14,
    #[error("NON_DETERMINISTIC_CLOCK_READ")]
    NonDeterministicClockRead = 15,
    // disc 16 为历史占位保留：永不复用（docs/42 §2.2）
    #[error("ERR_SCHEMA_VERSION_UNSUPPORTED")]
    SchemaVersionUnsupported = 17,
}

impl VlimoError {
    pub fn code(self) -> &'static str {
        match self {
            Self::SchemaInvalid => "ERR_SCHEMA_INVALID",
            Self::NodeTypeUnknown => "ERR_NODE_TYPE_UNKNOWN",
            Self::NodeNotFound => "ERR_NODE_NOT_FOUND",
            Self::ParamType => "ERR_PARAM_TYPE",
            Self::CycleDetected => "ERR_CYCLE_DETECTED",
            Self::TicksInvalid => "ERR_TICKS_INVALID",
            Self::BudgetExceeded => "BUDGET_EXCEEDED",
            Self::BudgetQueued => "BUDGET_QUEUED",
            Self::ValidateFail => "VALIDATE_FAIL",
            Self::RestoreFail => "RESTORE_FAIL",
            Self::HashMismatch => "HASH_MISMATCH",
            Self::AbiVersionMismatch => "ABI_VERSION_MISMATCH",
            Self::PersistFail => "PERSIST_FAIL",
            Self::ModuleRejected => "MODULE_REJECTED",
            Self::EvalError => "EVAL_ERROR",
            Self::NonDeterministicClockRead => "NON_DETERMINISTIC_CLOCK_READ",
            Self::SchemaVersionUnsupported => "ERR_SCHEMA_VERSION_UNSUPPORTED",
        }
    }

    pub fn discriminant(self) -> LeU32 {
        LeU32::new(self as u32)
    }

    /// 退出码映射（docs/26 §3.4）：
    /// 0=成功；1=通用；2=用法/schema；3=预算；4=验证；5=状态未变更；6=确定性门禁失败
    pub fn exit_code(self) -> i32 {
        match self {
            Self::SchemaInvalid
            | Self::NodeTypeUnknown
            | Self::NodeNotFound
            | Self::ParamType
            | Self::TicksInvalid
            | Self::AbiVersionMismatch
            | Self::ModuleRejected
            | Self::SchemaVersionUnsupported => 2,
            Self::BudgetExceeded | Self::BudgetQueued => 3,
            Self::ValidateFail => 4,
            Self::RestoreFail => 5,
            Self::HashMismatch | Self::NonDeterministicClockRead => 6,
            Self::CycleDetected | Self::EvalError | Self::PersistFail => 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn discriminant_lock() {
        let table = [
            (VlimoError::SchemaInvalid, 0),
            (VlimoError::NodeTypeUnknown, 1),
            (VlimoError::NodeNotFound, 2),
            (VlimoError::ParamType, 3),
            (VlimoError::CycleDetected, 4),
            (VlimoError::TicksInvalid, 5),
            (VlimoError::BudgetExceeded, 6),
            (VlimoError::BudgetQueued, 7),
            (VlimoError::ValidateFail, 8),
            (VlimoError::RestoreFail, 9),
            (VlimoError::HashMismatch, 10),
            (VlimoError::AbiVersionMismatch, 11),
            (VlimoError::PersistFail, 12),
            (VlimoError::ModuleRejected, 13),
            (VlimoError::EvalError, 14),
            (VlimoError::NonDeterministicClockRead, 15),
            // disc 16 占位保留（不复用）
            (VlimoError::SchemaVersionUnsupported, 17),
        ];
        for (e, d) in table {
            assert_eq!(e.discriminant().value(), d);
            assert!(!e.code().is_empty());
        }
        // 每项 code/exit 对齐 docs/42 §2.2 / docs/43 §4.2
        assert_eq!(VlimoError::SchemaVersionUnsupported.code(), "ERR_SCHEMA_VERSION_UNSUPPORTED");
        assert_eq!(VlimoError::SchemaVersionUnsupported.exit_code(), 2);
    }
}
