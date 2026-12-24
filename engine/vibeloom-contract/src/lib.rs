//! vibeloom-contract：五面窄契约（命令/查询/验证/快照回放/只读观察）+ 语义查询面 + 命令预算
//! + F5 资产账本/可复现创作包（AssetApi / BundleApi）+ F6 只读场景图契约（SceneApi）。
//! CLI 一命令 = 一契约调用（docs/26）。
pub mod asset;
pub mod budget;
pub mod command;
pub mod frame;
pub mod observe;
pub mod query;
pub mod scene;
pub mod semantic;
pub mod snapshot_api;
pub mod validation;

pub use asset::{
    replay_bundle_bytes, verify_bundle_bytes, AssetApi, AssetBlobFailure, BundleApi, BundleFailure,
};
pub use vibeloom_asset::{
    AssetExportBytes, AssetImportReceipt, AssetImportRequest, AssetLedger, AssetLedgerRow,
    BundleExportBytes, BundleReport, BundleVerifyChecks, ManifestReport, ReplayReport,
};
pub use vibeloom_asset::{
    AssetKind, FormatDigest, ASSET_MANIFEST_DOMAIN_SEP_LEN, BUNDLE_DOMAIN_SEP_LEN,
};
pub use budget::{Budget, BudgetPolicy, BUDGET_MAX_COMMANDS, BUDGET_MAX_COST};
pub use command::{CmdReceipt, CommandApi};
pub use frame::{export_json, ExportFile, ExportItem, FrameApi, FrameSequence, EXPORT_FORMAT_VERSION, EXPORT_KIND};
pub use observe::{scene_json, scene_svg_text, ObserveApi, SCENE_JSON_MAX_BYTES};
pub use vibeloom_observe::{
    project_scene as observe_project_scene, CameraDesc, FrameSummary, KeyframeDesc, RenderItem,
    RenderSettings, SceneDescription, Units, FIXED_SCALE, FORMAT_VERSION as SCENE_FORMAT_VERSION,
    SCENE_DOMAIN_SEP, SCENE_SCHEMA_VERSION,
};
pub use query::{AuditReport, AuditTarget, GraphFormat, GraphView, NodeView, QueryApi, StateSlice, ValueView};
pub use scene::SceneApi;
pub use vibeloom_scene::{
    derived_hash, scene_graph_hash, DescribeData, DerivedMeshItem, DerivedMeshPreimage, MeshItem,
    SceneGraphDescription, SceneGraphPreimage, SceneMeshReport, SCENE_GRAPH_DOMAIN_SEP,
    SCENE_GRAPH_DOMAIN_SEP_LEN,
};
pub use semantic::{ActorState, ReachReport, SemanticApi};
pub use snapshot_api::{parse_node_type, ReplayCommand, ReplayReceipt, RestoreReceipt, SnapshotApi, SnapshotReceipt};
pub use validation::{
    ValidationApi, ValidationResult, Validator, RULES, RULES_P2, RULES_P3, RULES_V01,
};

use std::path::Path;
use vibeloom_world::{
    CmdId, Event, EventType, EventLog, LeU64, LogicalHash, NodeId, SnapshotId, SnapshotStore,
    ValidateResult, VlimoError, World,
};

/// 新世界默认 `schema_version`（docs/52 §八：1 → 2 → 3；docs/72 C-1：3 → 4；docs/82 C-9：4 → 5）。
pub const DEFAULT_SCHEMA_VERSION: u32 = 5;

/// 契约对象：持有 World 主权状态 + 因果事件日志 + 快照存储 + 预算。
pub struct Contract {
    pub world: World,
    pub events: EventLog,
    pub store: SnapshotStore,
    pub budget: Budget,
    /// 副本执行（replay/verify）只读内存副本，禁止落盘污染原 World
    pub no_persist: bool,
}

impl Contract {
    pub fn open(
        root: impl Into<std::path::PathBuf>,
        seed: u64,
        max_commands: Option<u32>,
        max_cost: Option<u32>,
    ) -> Result<Self, VlimoError> {
        let store = SnapshotStore::new(root);
        let events = EventLog::new(Some(store.events_log()));
        let world = if store.world_bin().exists() {
            store.load_world()?
        } else {
            // 未初始化目录的隐式内存 World 按 schema_version = 5 构造（docs/82 C-9），不落盘
            let mut w = World::new(DEFAULT_SCHEMA_VERSION, seed);
            w.rng.state = LeU64::new(seed);
            w.recompute_hash();
            w
        };
        let mut world = world;
        let cmd_ids: Vec<String> = events
            .events
            .iter()
            .flat_map(|e| e.cmd_ids.iter().map(|c| c.as_str().to_string()))
            .collect();
        world.bump_cmd_seq_from(cmd_ids.iter().map(|s| s.as_str()));
        let budget = Budget::new(
            max_commands.unwrap_or(BUDGET_MAX_COMMANDS),
            max_cost.unwrap_or(BUDGET_MAX_COST),
        );
        Ok(Self { world, events, store, budget, no_persist: false })
    }

    /// init：不得覆盖已存在 World（无 --force）。默认写入 `schema_version = 5`（docs/82 C-9）。
    pub fn init(root: impl Into<std::path::PathBuf>, seed: u64) -> Result<Self, VlimoError> {
        Self::init_with_schema_version(root, seed, DEFAULT_SCHEMA_VERSION)
    }

    /// init（显式版本）：`schema_version ∈ {1,2,3,4,5}`，其余 → `ERR_SCHEMA_INVALID` 且不创建目录。
    pub fn init_with_schema_version(
        root: impl Into<std::path::PathBuf>,
        seed: u64,
        schema_version: u32,
    ) -> Result<Self, VlimoError> {
        if !vibeloom_world::SCHEMA_VERSION_SUPPORTED.contains(&schema_version) {
            return Err(VlimoError::SchemaInvalid);
        }
        let root: std::path::PathBuf = root.into();
        if root.join(".vibeloom").join("world.bin").exists() {
            return Err(VlimoError::SchemaInvalid);
        }
        let mut c = Self::open(root, seed, None, None)?;
        c.world = World::new(schema_version, seed);
        c.world.rng.state = LeU64::new(seed);
        c.world.recompute_hash();
        c.store.persist_world(&c.world)?;
        Ok(c)
    }

    pub fn persist(&self) -> Result<(), VlimoError> {
        if self.no_persist {
            return Ok(());
        }
        self.store.persist_world(&self.world)
    }

    pub fn record_event(&mut self, event: Event) -> Result<Event, VlimoError> {
        self.events.append(event)
    }
}

pub fn make_event(
    event_type: EventType,
    tick: u64,
    cmd_ids: Vec<CmdId>,
    affected_nodes: Vec<NodeId>,
    validate_result: ValidateResult,
    hash_before: LogicalHash,
    hash_after: LogicalHash,
    restore_source_sid: Option<SnapshotId>,
) -> Event {
    Event {
        seq: LeU64::new(0),
        event_type,
        tick: LeU64::new(tick),
        cmd_ids,
        input_digest: hash_before,
        affected_nodes,
        validate_result,
        hash_before,
        hash_after,
        restore_source_sid,
        chain_hash: LogicalHash::default(),
    }
}

/// 检查路径是否可作为 World 根目录。
pub fn validate_root(root: &Path) -> Result<(), VlimoError> {
    if root.as_os_str().is_empty() {
        return Err(VlimoError::SchemaInvalid);
    }
    Ok(())
}
