# VibeLoom / 织界 · F5 接口契约与 CLI（资产账本与可复现创作包）

> 文档编号：75 ｜ 版本：v0.5.0-F5 ｜ 阶段：Phase 4 接口设计（F5 契约面与命令行） ｜ 产出角色：架构师 高见远
> 依据 Skill：`api.api_design_orchestrator` / `api.endpoint_contract_design`（映射为 Rust trait + CLI 子命令契约）/ `api.openapi_spec_generator`（文件级 canonical JSON 契约，见 `docs/74 §12` 两份 JSON Schema）/ `architecture.api_standard`（统一返回体、错误码、退出码）
> 执行模式：**严格模式（strict）**（命中硬规则 5：新 schema 版本 / 内容寻址写入 / 只读 `verify`+`replay` / 路径守卫 / 哈希域新增）
> 上游输入：`docs/72`（§3.1 Asset 参数、§3.4 manifest、§3.5 bundle、§4.1/§4.2 CLI 行为、§5.1 错误码、§六 EX-F5-01..14、§七 AC-F5-01..27、§8.2 C-1..C-8）、`docs/73`（§1.2 A-F5-01..24 裁决、§4 模块与最小改动、§5 参数编码、§6 资产库协议、§7 逐字段 DTO 与哈希预映像与校验次序、§8.1 契约面/§8.2 命令树/§8.3 data 字段/§8.5 verify 场景/§8.6 样例字节、§9 护栏、§10 安全）、`docs/74`（§4 参数与 `AssetRef`、§6 manifest、§7 bundle、§8 校验层次与错误码映射、§9 护栏/边界、§11 `FV-F5-01..16`、§12 两份 JSON Schema、§13 严格模式补充与 `KL-F5-01..05`）、实际代码（`cli/vloom/src/{main,output}.rs`、`cli/vloom/src/commands/{frame,preview,init,node,verify,mod}.rs`、`engine/vibeloom-contract/src/{lib,observe,frame,command,snapshot_api,query,validation}.rs`、`engine/vibeloom-world/src/{error,snapshot,events,types}.rs`）
> 权威声明：本文是 F5 切片 **契约面 trait 逐方法签名与语义、7 条 CLI 子命令的参数/返回体/退出码、成功码与失败体形状、JSON 严格性、只读与确定性断言、契约测试矩阵、`f5-asset-bundle` 场景步骤、`gen_gh_f5.py` 职责** 的接口唯一裁决依据；与 `docs/72`/`docs/73`/`docs/74` 一致，不改需求语义、架构裁决与数据结构。凡上游未写死、由本文定稿的接口细节，逐条标注 `A-75-xx`（§1.2）。
> 沿用铁律：`VlimoError` 判别式表**零变化**（disc 0..15、17；**16 永不复用**）；`CommandKind`/`EventType`/`EvalMode` **零新增**；`DOMAIN_SEP = VIBELOOM_LOGIC_V1`、逻辑哈希公式、`LogicalStateProjection` 6 字段与序、`NodeProjection` 3 字段、`SnapshotPayload` 10 字段、postcard 口径**零改动**；**零新增 `VlimoError` 判别式 / 节点类型（除 `Asset=12`）/ 命令类型 / 事件类型**；既有 23 条叶命令语义与参数**零改动**；黄金值**禁预填**。
> **本文不含业务代码**：全部为 trait 签名、命令参数表、字段表、返回体样例（**哈希一律为占位符并标注「示意，非黄金值」**）、断言与用例。示例中的 `"0x…"` 均为**占位符**，**不得**作为 `GH-F5-*` 回填。

---

## 一、结论

- **F5 的接口增量 = 2 只读为主的 trait（7 个方法）+ 2 个新顶层命令组（7 条叶命令）**：
  - `AssetApi`（`engine/vibeloom-contract/src/asset.rs`）：`asset_ledger` / `asset_manifest` / `asset_export_bytes` 全 `&self`；**`asset_import` 是唯一 `&mut self`**（且只经 `CommandApi::submit` 改状态）。
  - `BundleApi`（同文件）：`bundle_export` / `bundle_verify` / `bundle_replay` **全 `&self`**，且 **`bundle_verify`/`bundle_replay` 的 `impl` 体内不得出现 `self.world`**（静态门禁计数 == 0）。
  - CLI：`vloom asset import|list|export|manifest`、`vloom bundle export|verify|replay` → 叶命令 **23 → 30**、顶层命令组 **18 → 20**（`docs/73 A-F5-07`）。
- **写盘归属（定盘，`A-75-01`）**：**`contract`/`asset` 只产字节与回执；`--out` 的落盘全部在 CLI 层**（复用 `frame::guard_out_path` + `write_export_file` / 新增 `write_export_bytes`）。**唯一例外**：`asset import` 的资产库 blob 写入在 `vibeloom-asset::store`（资产库自己封地，路径由 `--world` 决定、不受 `--out` 守卫约束）。
- **成功码**：`asset` 组 `ASSET_OK`、`bundle` 组 `BUNDLE_OK`（**非 `VlimoError` 成员**，与 `PREVIEW_OK` 同风格）；`verify --scenario f5-asset-bundle` 沿用 `REPLAY_MATCH`。
- **失败体形状（定盘，`A-75-03`）**：默认 `fail_error` → `{ok:false, code, data:null, error:<code>}`；**仅 3 类**失败带 `data`（且全部走既有 `fail_data`）：① `bundle verify`/`bundle replay` 的 L2 摘要失败 → `{verified:false, failed:"<locator>"}`（exit 6）；② `bundle replay --expect` 不符 → `{rebuilt_hash, expected}`（exit 6）；③ `asset export`/`asset manifest` 的 blob 级摘要失败 → `{failed:"blob:<0x sha256>"}`（exit 6）。
- **是否阻塞下一步**：否。trait 签名、命令参数、返回体键序、成功码、失败体、JSON 严格性、断言与用例齐备，后端可照图施工、QA 可照表写测、前端仅改 `web/src/scene/constants.js` 两处（`docs/74 §10.5`）。
- **最大风险**：① `bundle verify`/`replay` 在 CLI 层顺手调用 `crate::commands::open` → 触碰 `--world`（本文 §5.6 + 门禁）；② 把「`data.manifest` 与文件逐字节相等」按 `--pretty` 后的 stdout 文本比对 → 假红（`A-75-14`）；③ 把 `checks` 的**输出键序**与**求值/定位优先序**混为一谈 → 定位项错（`A-75-02`）；④ 给 `--kind` 加大小写不敏感而在 manifest 里写大写 `kind` → 键值域违规（`A-75-10`）；⑤ `asset export` 输出加了 LF → 字节级还原断言假红（`A-75-12`）。

### 1.1 事实基线（v0.4.0 读自源码，接口层）

| 项 | 事实 | 对本文约束 |
|---|---|---|
| 统一返回体 | `cli/vloom/src/output.rs`：`CliSuccess{ok, code, data, error:null}`；`CliFailure{ok, code, data:null, error}`；`succeed(code,data,pretty)` exit 0；`fail_error(e,pretty)` 用 `e.code()`/`e.exit_code()` 并 `eprintln!("{code}")`；`fail_data(code,msg,data,exit,pretty)` 带 `data` | F5 **零改动** `output.rs`；成功码/失败体形态沿用 |
| 退出码 | `VlimoError::exit_code()`：0/1/2/3/4/5/6（`SchemaInvalid→2`、`PersistFail→1`、`BudgetExceeded→3`、`ValidateFail→4`、`RestoreFail→5`、`HashMismatch→6`、`SchemaVersionUnsupported→2`） | 全部复用，零映射变更 |
| `--pretty` | 只改 stdout 的 `serde_json::to_string_pretty`；不影响写盘字节（`preview.rs` 已如此） | 记为 `A-75-14` |
| 路径守卫 | `frame.rs::guard_out_path(world_root, out)`（`docs/66 §3.5`，`preview` 已在用） | F5 三处 `--out` **复用同一函数**，零改动（`A-F5-06`） |
| 原子写 | `frame.rs::write_export_file(out, expected:&str) -> Result<u64,_>`：`<out>.tmp-<pid>` → `write_all` → `sync_all` → `rename` → **读回逐字节比对** → 目录 fsync；失败删 tmp | F5 新增 `write_export_bytes(out,&[u8])`，`write_export_file` 变 1 行委托（`docs/73 §4.2`） |
| 快照/事件 | `SnapshotStore{vibeloom_dir, snapshots_dir, world_bin, events_log, root}`；`encode_snapshot`/`decode_snapshot`（`VLSNAP1`）；`EventLog::read_file`/`verify_chain`；`EventJson` 11 键 | 全部零改动；`AssetStore::from_store(&self.store)` 用 `vibeloom_dir()`（`A-75-15`） |
| 契约面 | 6 个 trait：`CommandApi`/`QueryApi`/`ValidationApi`/`SnapshotApi`/`FrameApi`/`ObserveApi`；`Contract{world, events, store, budget, no_persist}` | F5 只**追加** `AssetApi`/`BundleApi`，不改既有 trait 与方法签名 |
| `node add` 先例 | 成功 `QUEUED` + `data.node_id = world.peek_node_id()` + `status:"PENDING"` + `hash` | `asset import` 沿用同一「预测 `node_id`」口径与硬编码 `status` 字面量风格（`A-75-16`） |

### 1.2 本文裁决清单（`docs/72/73/74` 未写死的接口细节）

| 裁决 ID | 裁决点 | 定稿 | 理由 |
|---|---|---|---|
| **A-75-01** | 写盘归属 | **contract/asset 只产字节**；`--out` 由 CLI 落盘（`write_export_file`/`write_export_bytes`）；**唯一在 asset 层写盘的是 `asset import` 的 blob**（`AssetStore::write_blob`） | 与 F4 `preview` 一致（`preview_cmd` 调 `write_preview_files`）；`--out` 守卫与"不写半截文件"属 CLI 呈现层职责；blob 是资产库自身数据面 |
| **A-75-02** | `checks` 的**输出键序**≠**求值/定位优先序** | 输出键序（冻结，按 `docs/72 §4.2`）：`bundle_hash, manifest_hash, event_chain, blobs, asset_refs, snapshot_hash`；求值与定位顺序（冻结，按 `docs/73 §7.8`）：`blobs → manifest_hash → snapshot_hash → asset_refs → event_chain → bundle_hash` | 前者是交互契约（外部可依赖的 JSON 形状），后者是诊断最强信号优先；两者用途不同，明文区分避免把"第一个 key"当"第一失败项" |
| **A-75-03** | 哪些失败带 `data` | 仅 3 类（见 §六.4）：bundle L2 摘要失败 `{verified:false, failed:"<locator>"}`；`replay --expect` 不符 `{rebuilt_hash, expected}`；`asset export`/`asset manifest` blob 摘要失败 `{failed:"blob:<0x sha256>"}`。其余全部 `fail_error`（`data:null`） | 只有"需要定位的摘要类失败"才有可枚举的载荷；`L0/L1` 类失败只需 `code`（与既有 `fail_error` 一致） |
| **A-75-04** | `out` / `assets_dir` 字段取值 | **回显用户传入字符串**（`Path::display()` / 拼接 `--world` 传入值 + `.vibeloom/assets`），**不绝对化、不 `canonicalize`、不进任何哈希** | 错误与回执不得回显与本次调用无关的绝对路径（§十二）；同时保证 stdout 可复现预期 |
| **A-75-05** | 成功 `data` 键序与可选键 | 键序 = §六.1 各表声明序（DTO 字段声明序）；**可选键**：`cmd_id`（`asset import` 非去重命中时）、`expected`（`bundle replay` 仅给出 `--expect` 时）→ `skip_serializing_if = Option::is_none`；**其余字段恒在** | 与 `preview.rs` 的 `skip_serializing_if` 先例一致；让"恒在键集合"可被断言 |
| **A-75-06** | `bundle_bytes` 语义 | **实际写出文件的字节数**（含末尾 `0x0A`）；`u64` | 可用 `stat -c%s` 直接对齐 |
| **A-75-07** | 每条新命令的**检查次序** | 统一：① clap 解析 → ② 参数值/组合校验（`--kind`、`--expect`、空 `--out`…）→ ③ 路径守卫（`--out`）→ ④ 预检（文件 `metadata`/体量）→ ⑤ 调 contract 方法 → ⑥ 原子写 + 读回 → ⑦ `succeed`；任一失败**先于任何写** | 与 `preview.rs`（`docs/66 §3.2`）同构：「防先写后错」 |
| **A-75-08** | JSON 严格性归因 | 重复键 / CRLF / BOM / 多 LF / 缩进 / 键重排 / 浮点 token → 一律 `ERR_SCHEMA_INVALID`（由 L1-2/L1-4/L1-6 拒）；未知字段 → `ERR_SCHEMA_INVALID`（L1-3 键集合闭合） | 见 §八 逐条归因表；F5 **无 JSON 输入命令行参数**（唯一 JSON 输入是 `--bundle` 文件） |
| **A-75-09** | 失败 `error` 字段文案 | `fail_error` → `error = code`（既有 `output.rs` 行为）；`fail_data` → `error = 一行稳定 msg`（不含路径、不含 sha 之外用户输入） | 机器消费以 `code` 为准（`docs/72 §六 统一原则`）；不引入新文案体系 |
| **A-75-10** | `--kind` 与扩展名的大小写口径 | `--kind` **严格小写三字面量** `gltf\|obj\|png`（其它含大写 → `ERR_PARAM_TYPE`）；**扩展名判定大小写不敏感**（`to_ascii_lowercase`）；manifest/bundle 的 `kind` 恒为小写 `code_name()` | `--kind` 是显式机器参数（严格可断言）；扩展名受文件系统惯例影响（宽容判定）；输出侧恒小写保证键值域闭合 |
| **A-75-11** | `asset export` 的 `verified:true` | 含义 = **写后读回**的字节 `sha256` 与 `byte_len` 与声明一致（即 `write_export_bytes` 读回比对成功） | 与 AC-F5-07「逐字节还原」对齐，使其可在 `data` 中可见 |
| **A-75-12** | `asset export` 是否加末尾 LF | **不加**：`--out` 是原始资产字节的逐字节副本（`write_export_bytes`，期望值 = blob 字节）；`asset manifest` / `bundle export` **加**末尾恰一个 `0x0A`（`write_export_file`，期望值 = canonical JSON + LF） | `asset export` 的验收是"`sha256` == 原文件"（AC-F5-07），加 LF 即假红 |
| **A-75-13** | `asset manifest` 的 `data.manifest` 与文件关系 | `data.manifest` 是 **manifest 对象**；判据 `canonical_json(data.manifest) + "\n"` **逐字节等于** `--out` 文件；**`--pretty` 下只对 stdout 排版生效，不改变该判据的比对方式** | `docs/72 §4.1`「`data.manifest` 与 `--out` 文件逐字节相等」；`docs/74 §6.3` 规范化定义 |
| **A-75-14** | `--pretty` 影响面 | 只影响 stdout 缩进；`--out` 写盘字节、`manifest`/`bundle` 内容、`data.manifest` 的重序列化口径**均不随 `--pretty` 变** | 与 `docs/66 §3.1` 同款约定 |
| **A-75-15** | 根目录访问器 | `AssetStore::from_store(&store)`（内部调既有 `SnapshotStore::vibeloom_dir()`）+ `AssetStore::from_vibeloom_dir(PathBuf)`；**不新增 `SnapshotStore` 方法、不在 asset/contract 里另拼 `".vibeloom"` 字面量** | `docs/73 §8.1`；保持单一路径真源 |
| **A-75-16** | `asset_id` 预测语义（承接 `KL-F5-02`） | `asset_id = world.peek_node_id()`（与 `node add` 同口径）；若同时存在其它 `pending` 的 `NodeAdd`，**实际分配 id 可能不同**；文档与产出文案统一注明「应用后以 `asset list` 为准」 | 不引入新的"预览 id"API；与既有先例一致 |
| **A-75-17** | `bundle verify`/`replay` 与 `--world` | **完全忽略**（不 `Contract::open`、不读不写任何世界文件、不建目录）；`--world` 是全局参数但不被这两条命令使用，须在 `--help` 与文档写明 | `docs/73 A-F5-12`：零写最彻底实现；`A-75-17` 固定该行为为**契约**（可测） |
| **A-75-18** | 成功 `data` 中 `checks` 之外是否回显 `checks` 的布尔计数 | 不回显；`verified:true` 已等价于"6 项全真" | 避免冗余字段成为第二真源 |
| **A-75-19** | `EX-F5-01..14` **未覆盖**但必须定码的 5 个接口情形 | ① 0 字节输入（`--file`/`--bundle`）→ `ERR_SCHEMA_INVALID`；② `--expect` 格式非法 → `ERR_PARAM_TYPE`；③ `bundle export` 存在 pending → `VALIDATE_FAIL` 且 **`data:null`**（不带 `failed`）；④ L1 结构/规范化失败**不带** `failed`（无 locator，`data:null`）；⑤ `VLSNAP1` 容器失败（魔数/`format_version`/校验和/最短长度/解码失败）→ `RESTORE_FAIL` | 使 EX 表在接口层闭合，QA 可对每个失败断言 `code`/`exit`/`data` 三元组 |

---

## 二、契约面（`engine/vibeloom-contract/src/asset.rs`）

### 2.1 `AssetApi` / `BundleApi` 逐方法签名与语义

```rust
//! F5 契约面：资产账本（AssetApi）+ 可复现创作包（BundleApi）。
//! 只读铁律：除 `AssetApi::asset_import` 外全部 `&self`；`bundle_verify`/`bundle_replay`
//! 的 impl 体内不得出现 `self.world`（`scripts/check_no_mut_world.sh` 计数断言 == 0）。
//! 本模块只产字节与回执；`--out` 落盘在 CLI 层（A-75-01）。

pub trait AssetApi {
    /// 只读账本视图（CLI `asset list`）。只看**已应用** `Asset` 节点（忽略 pending_commands）。
    /// 排序：`(sha256 32B 字节序升序, node_id UTF-8 字节序升序)`。
    /// `blob_present` = 仅 `symlink_metadata` 探测（存在 ∧ 普通文件 ∧ 大小 == byte_len）。
    /// **不读 blob 内容、不重算 sha256、不重解析 format_digest**（`A-F5-13`）。
    /// 不创建 `assets/` 目录；不 persist / record_event / recompute_hash / budget.check。
    fn asset_ledger(&self) -> Result<AssetLedger, VlimoError>;

    /// 只读生成 manifest（CLI `asset manifest`）。对每个已应用 Asset 节点：
    /// 读 blob（`read_blob`）→ 跨键校验（sha256/byte_len/kind/av）→ **由 blob 字节重算**
    /// `format_digest` → 构 `ManifestPreimage` → `manifest_hash` → 返回 DTO + canonical 字节。
    /// 失败：blob 缺失/符号链接/非普通文件 → `RESTORE_FAIL`；摘要不符 → `HASH_MISMATCH`；
    /// 重解析格式非法 → `ERR_SCHEMA_INVALID`；序列化后 > 1 MiB → `BUDGET_EXCEEDED`。
    /// 空账本合法（`assets: []`, `asset_count: 0`）。零写。
    fn asset_manifest(&self) -> Result<ManifestReport, VlimoError>;

    /// 只读取单资产字节（CLI `asset export`）。`id` 不存在 → `ERR_NODE_NOT_FOUND`；
    /// 节点非 `Asset` → `ERR_PARAM_TYPE`；blob 缺失/不可读/符号链接/非普通文件 → `RESTORE_FAIL`；
    /// `sha256(blob) != h0..h3` 或 `len != byte_len` → `HASH_MISMATCH`。
    /// 返回**原始字节**（不加 LF）与回执字段（不写盘）。
    fn asset_export_bytes(&self, id: &NodeId) -> Result<AssetExportBytes, VlimoError>;

    /// 【唯一 `&mut`】导入（CLI `asset import`）。次序见 §3.2；失败清理见 §3.4。
    /// 状态变更只经 `CommandApi::submit`（沿用命令预算与内核二次校验）。
    fn asset_import(&mut self, req: &AssetImportRequest) -> Result<AssetImportReceipt, VlimoError>;
}

pub trait BundleApi {
    /// 只读导出（CLI `bundle export`）。四关（G1 快照可加载 → G2 事件链 → G3 无 pending
    /// → G4 资产齐备，`docs/74 §7.8`）→ 重建 manifest → 构 Bundle → 体量预检 → 返回字节 + 回执。
    /// **不写盘**（`--out` 由 CLI 落盘）；零 `&mut World`。
    fn bundle_export(&self) -> Result<BundleExportBytes, VlimoError>;

    /// 只读校验外部 bundle 字节（CLI `bundle verify`）。**不读 `self.world`**。
    /// L0 → L1（10 项）→ L2（6 项，定位优先序见 A-75-02）。
    /// 摘要失败返回 `Err(HASH_MISMATCH)`，定位由 `verify_bundle_bytes` 的 `failed: Option<&'static str>`
    /// 承载（CLI 转 `fail_data`，`A-75-03`）。
    fn bundle_verify(&self, bundle: &[u8]) -> Result<BundleReport, VlimoError>;

    /// 只读回放（CLI `bundle replay`）：**同一** `verify_bundle_bytes` 通过后，
    /// 再 `decode_snapshot` → `World::from_payload`（内存副本）→ `rebuilt_hash = world.hash()`；
    /// `matched` 判据见 §5.4。零写、零临时目录、零临时文件。**不读 `self.world`**。
    fn bundle_replay(&self, bundle: &[u8], expect: Option<&LogicalHash>)
        -> Result<ReplayReport, VlimoError>;
}
```

**只读保证（逐条可判定；`docs/73 §8.1` 表的接口落点）**

| 方法 | 签名 | 允许的写面 | 门禁 |
|---|---|---|---|
| `asset_ledger` | `&self` | 无 | `check_no_mut_world.sh` 6 条 `fn …(&mut` 否定 grep + `vibeloom-asset/src` 目录禁 `&mut World`/`persist`/`record_event`/`recompute_hash` |
| `asset_manifest` | `&self` | 无 | 同上 |
| `asset_export_bytes` | `&self` | 无 | 同上 |
| `asset_import` | `&mut self` | `assets/<hex>`（仅本次新建）+ `CommandApi::submit` | 同上（`&mut self` 允许，`&mut World` 禁止） |
| `bundle_export` | `&self` | 无 | 同上 |
| `bundle_verify` | `&self` | 无 | 同上 + awk 区块计数：`fn bundle_verify` 体内 `self\.world` == **0** |
| `bundle_replay` | `&self` | 无（内存副本） | 同上 + 同款计数 == **0** |

**入参语义（`AssetImportRequest`，`vibeloom-asset::report`）**

| 字段 | 类型 | 语义 | 约束 |
|---|---|---|---|
| `file` | `PathBuf` | 待导入外部文件 | 存在 ∧ 普通文件 ∧ `1 ≤ len ≤ 8_388_608`；由 CLI 预检后传入（`asset_import` 内**再判一次**长度上限，防竞态） |
| `kind_hint` | `Option<AssetKind>` | `--kind` 解析结果 | `Some` 时必须与**可判定**扩展名一致，否则 `ERR_SCHEMA_INVALID`；`None` 时仅靠扩展名 |
| `assets_dir` | 由 `AssetStore` 提供（不再单独传参） | — | `AssetStore::from_store(&self.store)`（`A-75-15`） |

> `AssetImportRequest` 只带「外部输入」侧数据；**不携带** `node_id`/`av`/`sha256`（全部由内核与资产层产生，禁止调用方注入）。

### 2.2 与既有 6 个 trait 的关系（不许越界）

| 面 | 关系 | 边界（`docs/72 §2.1`、`docs/74 §2.3`） |
|---|---|---|
| `CommandApi`（`submit`/`submit_batch`/`contains_cmd`） | **唯一状态写通道**：`asset_import` 内部调用 `submit(NodeAdd)`；`submit` 沿用 `txn::validate_command` + `Budget::check` + `record_event` + `persist` | 资产层**不得**自己插 `world.nodes` / `pending_commands` / 写 `world.bin`；预算与二次校验不得绕过 `submit` |
| `QueryApi`（`node_list`/`hash`/`events`/`audit`…） | **并列只读**；`--kind` 取值**不扩**；`node list --type asset` 通过既有 `parse_node_type` 自然可用 | 不往 `QueryApi` 塞资产字段；`node_list` 视图不加 `AssetRef` 派生列 |
| `ValidationApi`（`validate`，11 条规则） | **无调用**：`asset`/`bundle` 命令**不触发** `validate`（沿用「frame/export/preview 不得 validate」禁令） | 规则集零新增（`SQ-*` 不变）；`bundle export` 的「无 pending」是**导出前守卫**，不是新规则 |
| `SnapshotApi`（`save`/`list`/`restore`/`replay`） | **数据共享、职责不替代**：`bundle_export` 用 `encode_snapshot`/`decode_snapshot`、`bundle_replay` 用 `World::from_payload`；`snapshot`/`restore` 语义零改动 | `bundle replay` **不是** `SnapshotApi::replay`（后者按命令序列重放）；两条路径不互相调用、不共享 receipt 类型 |
| `FrameApi` / `ObserveApi` | **无关系**：`Asset` 不投影 `render_items`，不产生帧/场景描述 | 不调 `frame_at`/`export_sequence`/`project_scene` |
| 事件类型 | **零新增**：`asset_import` 的事件全部由 `submit`/`step` 既有路径产生（`TXN_APPLIED`/`TICK_HASH`） | 只读命令不产生任何事件 |

### 2.3 输入/输出 DTO 与 `Contract` 依赖（最小改动）

| 型别 | 所在 | 用途 |
|---|---|---|
| `AssetLedger` / `AssetLedgerRow` | `vibeloom-asset::report` | `asset_ledger` 返回；`derive Serialize` |
| `AssetImportRequest` / `AssetImportReceipt` | 同上 | `asset_import` 入参/回执 |
| `AssetExportBytes`（`bytes: Vec<u8>` + 元数据） | 同上 | `asset_export_bytes` 返回 |
| `ManifestReport`（含 `manifest: Manifest` + `json: String`） | 同上 | `asset_manifest` 返回 |
| `BundleExportBytes`（`json: String` + 回执） | 同上 | `bundle_export` 返回 |
| `BundleReport`（`verified`, `failed: Option<&'static str>`, `checks`, 计数） | 同上 | `bundle_verify` 返回 |
| `ReplayReport`（`rebuilt_hash`, `expected: Option<LogicalHash>`, `matched: bool`, 计数） | 同上 | `bundle_replay` 返回 |

- `Contract` 侧只新增 `pub mod asset;` 与 `Contract` 上的 `AssetApi`/`BundleApi` 实现；**不新增 `Contract` 字段**（`world`/`events`/`store`/`budget`/`no_persist` 五项不变）。
- 资产库句柄由 `AssetStore::from_store(&self.store)` 现场构造（**不缓存**，避免 `Contract` 结构与快照/拷贝语义变化）。
- `Contract::open` 行为零改动：读 `world.bin`（若存在）/`events.log`（若存在）；不创建目录。因此 `asset list` 在**未 init** 目录上＝隐式世界（`schema_version = 4`）+ 空账本，`ASSET_OK`/exit 0。
- 既有两个 read-only 契约文件零改动：`observe.rs`、`frame.rs`（仅新增 `write_export_bytes` 的 CLI 侧助手不在 contract）。

---

## 三、`vloom asset` 完整 CLI 契约（4 子命令）

### 3.1 命令树与全局参数（`docs/73 §8.2`，计数定盘 `A-F5-07`）

```text
vloom [--world <DIR>] [--json] [--pretty] [--seed <i64>] [--budget <N>]
  └── asset
        ├── import   --file <path> [--kind <gltf|obj|png>]
        ├── list
        ├── export   --id <node_id> --out <file>
        └── manifest --out <file>
```

- 全局默认：`--world "."`、`--json`（默认）、`--pretty` 关、`--seed` 缺省 0、`--budget` 缺省（≤256 钳制，`Budget::new` 唯一构造器）。
- 新命令**不新增**全局参数；`--json` 恒为默认（结构化输出恒开，`--pretty` 仅排版）。

### 3.2 `asset import`

| 参数 | 形态 | 必填 | 默认 | 约束 / 失败码 |
|---|---|---|---|---|
| `--file <path>` | 路径 | **是** | 无 | 空/不存在/不可读/为目录/非普通文件（跟随符号链接后判定）→ `ERR_PARAM_TYPE`（exit 2）；`len > 8_388_608` → `BUDGET_EXCEEDED`（exit 3）；`len == 0` → `ERR_SCHEMA_INVALID`（0 字节文件不是三类资产） |
| `--kind <gltf\|obj\|png>` | 字符串（**手工解析**） | 否 | 无（由扩展名判定） | 非三字面量（含大写/空串/带空格）→ `ERR_PARAM_TYPE`；与可判定扩展名不等 → `ERR_SCHEMA_INVALID`；扩展名不可判（`.glb`、无后缀、其它）而给了 `--kind` → 按 `--kind` 解析（内容不符自然在解析期拒）；两者皆无 → `ERR_SCHEMA_INVALID` |

**检查次序（冻结，`A-75-07`）**

```text
① clap → ② --file 非空 + --kind 字面量合法（ERR_PARAM_TYPE）
→ ③ --file metadata 判定（存在/普通文件；ERR_PARAM_TYPE）+ len 上限（BUDGET_EXCEEDED）
→ ④ 格式判定 resolve_kind(--kind, 扩展名)（ERR_SCHEMA_INVALID）
→ ⑤ 读字节（带上限）→ 最小结构校验（gltf/obj/png）→ (FormatDigest, byte_len, sha256)
      · 结构非法 → ERR_SCHEMA_INVALID；chunks>4096 → BUDGET_EXCEEDED
→ ⑥ Contract::open（只读载入）→ 预检（写 blob 之前）：
      (a) txn::validate_command(NodeAdd{Asset, params}) → sv<4 → ERR_SCHEMA_VERSION_UNSUPPORTED
      (b) Budget::check(world, cost=10) → BUDGET_EXCEEDED / BUDGET_QUEUED
      (c) 已应用 Asset 节点数 ≥ 256 → BUDGET_EXCEEDED
→ ⑦ 去重判定（四元组 (kind,sha256,byte_len,av=1) 只比已应用节点）
      · 命中 → 返回 deduped=true / status="APPLIED" / 不写 blob / 不入队（零写、hash 不变）
→ ⑧ write_blob（原子、不覆盖；一致则幂等复用 created=false）
→ ⑨ submit(NodeAdd)（唯一状态写）；失败 → 回滚 §3.4
→ ⑩ 组装 receipt → succeed("ASSET_OK", …)
```

**成功返回体（`ASSET_OK`，exit 0，`data` 键序 = 冻结 `A-75-05`）**

| # | 字段 | 类型 | 说明 |
|---|---|---|---|
| 1 | `asset_id` | string | 新节点 id（`world.peek_node_id()` 的**预测值**，`A-75-16`）；去重命中时为既有最小 `node_id` |
| 2 | `kind` | string | `"gltf"\|"obj"\|"png"`（小写） |
| 3 | `sha256` | string | `"0x" + 64 位小写 hex` |
| 4 | `byte_len` | 整数 | `1..=8_388_608` |
| 5 | `asset_schema_version` | 整数 | 恒 `1` |
| 6 | `format_digest` | object | 按 kind 的精确键集合（gltf 6 / obj 5 / png 9） |
| 7 | `deduped` | bool | 去重命中 = `true`（此时**无新命令**、预算未消费、`world_hash` 不变） |
| 8 | `cmd_id` | string | **仅非去重命中时存在**（`Option` + `skip`）；去重命中时该键**省略** |
| 9 | `status` | string | `PENDING` / `BUDGET_QUEUED` / `APPLIED`（去重命中） |
| 10 | `world_hash` | string | 提交后的 `world.hash()`（`0x`+64 小写） |
| 11 | `assets_dir` | string | `<--world 原样>/.vibeloom/assets`（`A-75-04`） |

**失败路径（全部零副作用：无 blob 新增、无 `.tmp` 残留、`world.bin`/`events.log` 字节不变）**

| 触发 | code | exit | data |
|---|---|---|---|
| `--file` 空/缺失/为目录；`--kind` 字面量非法 | `ERR_PARAM_TYPE` | 2 | `null` |
| 格式不可判定 / 结构非法（外部 URI、`asset.version` 非 `2.x`、`.glb`、非 ASCII OBJ、PNG CRC/截断/尾随/IHDR 越界） | `ERR_SCHEMA_INVALID` | 2 | `null` |
| 0 字节文件 | `ERR_SCHEMA_INVALID` | 2 | `null` |
| 世界 sv ∈ {1,2,3} | `ERR_SCHEMA_VERSION_UNSUPPORTED` | 2 | `null` |
| 单资产 > 8 MiB / 资产数 ≥ 256 / PNG chunks > 4096 | `BUDGET_EXCEEDED` | 3 | `null` |
| 预算排队（`Defer` 策略） | `BUDGET_QUEUED` | 3 | `null` |
| blob 已存在但内容不符；写后读回不符 | `HASH_MISMATCH` | 6 | `null`（`error = "HASH_MISMATCH"`） |
| blob 写盘失败（权限/磁盘满/`assets/` 为符号链接） | `PERSIST_FAIL` / `RESTORE_FAIL` | 1 / 5 | `null` |

> 去重命中**不是失败**：`ASSET_OK` + `deduped:true` + `status:"APPLIED"`（`A-F5-10`）。
> 预算排队（`BUDGET_QUEUED`）与「预算硬拒（`BUDGET_EXCEEDED`）」同码族不同判别式（disc 7 / disc 6），两者均 exit 3。

### 3.3 `asset list`

| 参数 | 约束 |
|---|---|
| （无子命令参数） | 仅用全局 `--world` |

**成功返回体（`ASSET_OK`，exit 0）**

| # | 字段 | 类型 | 说明 |
|---|---|---|---|
| 1 | `asset_count` | 整数 | 已应用 `Asset` 节点数（`0..=256`） |
| 2 | `assets` | array | 按 `(sha256, node_id)` 升序；元素见下（**6 键**，`format_digest` 恒省略，`A-F5-13`） |

`assets[]` 元素（声明序）

| # | 键 | 类型 | 说明 |
|---|---|---|---|
| 1 | `node_id` | string | 资产 id |
| 2 | `kind` | string | `gltf\|obj\|png` |
| 3 | `sha256` | string | `0x`+64 小写（由 `h0..h3` 重建，不读 blob） |
| 4 | `byte_len` | 整数 | 参数 `len` |
| 5 | `asset_schema_version` | 整数 | 参数 `av`（恒 1） |
| 6 | `blob_present` | bool | 只嗅探：`assets/<hex>` 存在 ∧ 普通文件（非符号链接）∧ 大小 == `byte_len`；**不读内容** |

- 空账本合法：`{"asset_count":0,"assets":[]}`（EX-F5-14）。
- 失败：`--world` 指向的 `world.bin` 不可解析/校验失败 → `RESTORE_FAIL`（exit 5，data `null`）。**不创建 `assets/` 目录**。

### 3.4 `asset export`

| 参数 | 必填 | 约束 / 失败码 |
|---|---|---|
| `--id <node_id>` | 是 | 不存在 → `ERR_NODE_NOT_FOUND`（exit 2）；存在但 `kind != Asset` → `ERR_PARAM_TYPE`（exit 2） |
| `--out <file>` | 是 | 空 → `ERR_PARAM_TYPE`；落 `<world>/.vibeloom/` 内 → `ERR_PARAM_TYPE`（§十二）；为已存在目录 → `PERSIST_FAIL`（exit 1）；父目录不存在 → `PERSIST_FAIL` |

**成功返回体（`ASSET_OK`，exit 0）**

| # | 字段 | 类型 | 说明 |
|---|---|---|---|
| 1 | `asset_id` | string | 请求的 `--id` 原样 |
| 2 | `kind` | string | `gltf\|obj\|png` |
| 3 | `sha256` | string | `0x`+64 小写（实测 blob == 参数 `h0..h3`） |
| 4 | `byte_len` | 整数 | 实测长度 |
| 5 | `out` | string | 用户传入串（`A-75-04`） |
| 6 | `verified` | bool | 写后读回比对通过（恒 `true`，`A-75-11`） |

- **写盘**：`write_export_bytes(out, blob_bytes)`（**不加 LF**，`A-75-12`）；产物与原文件**逐字节相同**（AC-F5-07）。
- 失败：blob 缺失/不可读/符号链接/非普通文件 → `RESTORE_FAIL`（exit 5）；`sha256` 或 `byte_len` 与参数不符 → `HASH_MISMATCH` + `data = {failed: "blob:<0x sha256>"}`（exit 6，`A-75-03`）——**不修复、不覆盖 blob**；写失败 → `PERSIST_FAIL`（exit 1，无 `.tmp` 残留、原目标文件字节不变）。

### 3.5 `asset manifest`

| 参数 | 必填 | 约束 / 失败码 |
|---|---|---|
| `--out <file>` | 是 | 同 §3.4 的 `--out` 规则 |

**成功返回体（`ASSET_OK`，exit 0）**

| # | 字段 | 类型 | 说明 |
|---|---|---|---|
| 1 | `manifest_hash` | string | `0x`+64 小写（域 `VIBELOOM_ASSET_MANIFEST_V1`，`docs/74 §6.4`） |
| 2 | `asset_count` | 整数 | `0..=256` |
| 3 | `source_hash` | string | 生成瞬间 `world.hash()`（只读绑定，不回写） |
| 4 | `world_schema_version` | 整数 | `∈ {1,2,3,4}`（v1~3 空账本如实写 1/2/3） |
| 5 | `manifest_schema_version` | 整数 | 恒 `1` |
| 6 | `format_version` | 整数 | 恒 `1` |
| 7 | `out` | string | 用户传入串 |
| 8 | `manifest` | object | **完整 7 键 manifest 对象**（含 `manifest_hash`）；`canonical_json(data.manifest)+"\n"` == 文件字节（`A-75-13`） |

**失败路径**（零写、不产文件）

| 触发 | code | exit | data |
|---|---|---|---|
| `--out` 为空 / 落 `.vibeloom/` | `ERR_PARAM_TYPE` | 2 | `null` |
| 任一已应用 `Asset` 节点的 blob 缺失/不可读/符号链接/非普通文件 | `RESTORE_FAIL` | 5 | `null` |
| blob `sha256`/`byte_len` 与参数不符 | `HASH_MISMATCH` | 6 | `{failed:"blob:<0x sha256>"}` |
| 重解析 blob 得 `format_digest` 时格式非法（或 `format != kind`） | `ERR_SCHEMA_INVALID` | 2 | `null` |
| manifest 序列化后 > 1 MiB | `BUDGET_EXCEEDED` | 3 | `null` |
| 写盘失败 | `PERSIST_FAIL` | 1 | `null` |

> **零 World 写入**：不 `persist`、不 `recompute_hash`、不 `record_event`、不消费预算；`world.bin`/`events.log`/`assets/` 前后逐字节不变。

---

## 四、`vloom bundle` 完整 CLI 契约（3 子命令）

### 4.1 命令树

```text
vloom [--world <DIR>] [--json] [--pretty]
  └── bundle
        ├── export --out <file>
        ├── verify --bundle <file>
        └── replay --bundle <file> [--expect <0x+64hex>]
```

> `verify` / `replay` **不读 `--world`**（`A-75-17`）：CLI 参数解析后**不调用** `crate::commands::open`，也不构造任何世界对象。因此它们可在任意目录（甚至不是 World 的目录）运行。

### 4.2 `bundle export`

| 参数 | 必填 | 约束 / 失败码 |
|---|---|---|
| `--out <file>` | 是 | 同 §3.4/§3.5 的 `--out` 规则（空或落 `.vibeloom/` → `ERR_PARAM_TYPE`；目录/父目录缺失 → `PERSIST_FAIL`） |

**成功返回体（`BUNDLE_OK`，exit 0）**

| # | 字段 | 类型 | 说明 |
|---|---|---|---|
| 1 | `bundle_hash` | string | `0x`+64 小写（域 `VIBELOOM_BUNDLE_V1`，`docs/74 §7.6`） |
| 2 | `manifest_hash` | string | 包内 `asset_manifest.manifest_hash` |
| 3 | `world_schema_version` | 整数 | `∈ {1,2,3,4}` |
| 4 | `source_hash` | string | 导出瞬间 `world.hash()` |
| 5 | `event_count` | 整数 | `events.len()` |
| 6 | `asset_count` | 整数 | `asset_manifest.asset_count` |
| 7 | `bundle_bytes` | 整数 | 写出文件的字节数（含末尾 `0x0A`，`A-75-06`） |
| 8 | `out` | string | 用户传入串 |
| 9 | `format_version` | 整数 | 恒 `1` |
| 10 | `bundle_schema_version` | 整数 | 恒 `1` |

**失败路径（四关 + 体量 + 写盘；任一失败不产文件、不改 World）**

| 关/触发 | code | exit | data |
|---|---|---|---|
| G1 快照不可加载（`encode/decode`/重建 hash 不符） | `RESTORE_FAIL` | 5 | `null` |
| G2 事件链断裂 | `HASH_MISMATCH` | 6 | `null` |
| G3 存在 pending 命令 | `VALIDATE_FAIL` | 4 | `null` |
| G4 blob 缺失/不可读/符号链接/非普通文件 | `RESTORE_FAIL` | 5 | `null` |
| G4 blob 摘要/长度与参数不符 | `HASH_MISMATCH` | 6 | `null` |
| manifest 重解析格式非法 | `ERR_SCHEMA_INVALID` | 2 | `null` |
| 体量预检 / 序列化后 > 32 MiB | `BUDGET_EXCEEDED` | 3 | `null` |
| `--out` 越界 | `ERR_PARAM_TYPE` | 2 | `null` |
| 写盘失败 | `PERSIST_FAIL` | 1 | `null` |
| `--world` 世界不可加载（`world.bin` 校验失败） | `RESTORE_FAIL` | 5 | `null` |

> 世界 `schema_version ∈ {1,2,3}` 且**空账本**时 `bundle export` **成功**（`world_schema_version` 如实写 1/2/3，`assets: []`、`asset_count: 0`）；只有「存在 pending」才会 `VALIDATE_FAIL`。

### 4.3 `bundle verify`

| 参数 | 必填 | 约束 / 失败码 |
|---|---|---|
| `--bundle <file>` | 是 | 不存在/不可读/为目录/非普通文件 → `RESTORE_FAIL`（exit 5）；`len > 33_554_432` → `BUDGET_EXCEEDED`（exit 3）；`len == 0` → `ERR_SCHEMA_INVALID`（exit 2） |

**成功返回体（`BUNDLE_OK`，exit 0）**

| # | 字段 | 类型 | 说明 |
|---|---|---|---|
| 1 | `verified` | bool | 恒 `true`（等价 6 项 `checks` 全真，`A-75-18`） |
| 2 | `bundle_hash` | string | 重算后的 `bundle_hash` |
| 3 | `manifest_hash` | string | 包内 manifest 的 `manifest_hash`（重算通过后） |
| 4 | `asset_count` | 整数 | `len(asset_manifest.assets)` |
| 5 | `event_count` | 整数 | `len(events)` |
| 6 | `world_schema_version` | 整数 | 包内值 |
| 7 | `checks` | object | **6 键，键序冻结（`A-75-02`）**：`bundle_hash, manifest_hash, event_chain, blobs, asset_refs, snapshot_hash`，值全 `true` |

**失败定位（`failed` 取值表，定位优先序 = 取值顺序）**

| 序 | `failed` 取值 | 触发 | code / exit |
|---|---|---|---|
| 1 | `blob:<0x sha256>` | 内嵌 blob 解码后长度/摘要不符，或其 `format_digest` 重算不符 | `HASH_MISMATCH` / 6 |
| 2 | `manifest_hash` | manifest 重算不符 | `HASH_MISMATCH` / 6 |
| 3 | `snapshot_hash` | 快照重建后 `hash != payload.logical_hash` | `HASH_MISMATCH` / 6 |
| 4 | `asset_refs` | 快照内 `Asset` 节点集合与 manifest 条目不一致（含多出/缺失/参数不符） | `HASH_MISMATCH` / 6 |
| 5 | `event_chain` | 事件链重算不符或末条 `chain_hash != event_chain_head`（含空数组时 `!= genesis`） | `HASH_MISMATCH` / 6 |
| 6 | `bundle_hash` | `bundle_hash` 重算不符（以上 5 项皆真时的兜底） | `HASH_MISMATCH` / 6 |

**非摘要类失败（`fail_error`，`data: null`）**

| 触发 | code | exit |
|---|---|---|
| `--bundle` 不存在/不可读/为目录/非普通文件 | `RESTORE_FAIL` | 5 |
| `len == 0` | `ERR_SCHEMA_INVALID` | 2 |
| `len > 33_554_432` | `BUDGET_EXCEEDED` | 3 |
| 非法 UTF-8 / 非法 JSON / 顶层非 object / 键集合不符 / 类型错 / 整数值越界 | `ERR_SCHEMA_INVALID` | 2 |
| base64 非严格（长度、字母表、填充、重编码不等） | `ERR_SCHEMA_INVALID` | 2 |
| 规范化断言失败（缩进/键重排/CRLF/多 LF/浮点 token/重复键） | `ERR_SCHEMA_INVALID` | 2 |
| `format_version != 1` / `manifest.format_version != 1` / `world_schema_version != payload.schema_version` / `asset_count != len(assets)` / 排序错 / 集合互含失败 / 计数 > 256（结构层先判） | `ERR_SCHEMA_INVALID`（`>256` → `BUDGET_EXCEEDED`） | 2 / 3 |
| `bundle_schema_version` / `manifest_schema_version` / `world_schema_version` 不在支持集 | `ERR_SCHEMA_VERSION_UNSUPPORTED` | 2 |
| `VLSNAP1` 魔数/版本/校验和/最短长度失败 | `RESTORE_FAIL` | 5 |

### 4.4 `bundle replay`

| 参数 | 必填 | 约束 / 失败码 |
|---|---|---|
| `--bundle <file>` | 是 | 同 §4.3 |
| `--expect <hash>` | 否 | 必须严格匹配 `^0x[0-9a-f]{64}$`（**小写**）；否则 `ERR_PARAM_TYPE`（exit 2）。**不做**大小写归一、不接受裸 hex、不接受 `0X` 前缀 |

**`matched` 判据（冻结）**

```text
matched = (rebuilt_hash == payload.logical_hash) && (expect.is_none() || expect == Some(rebuilt_hash))
```

- `expect` 缺省时：`matched` = `rebuilt_hash == payload.logical_hash`（即 `verify` 的 `snapshot_hash` 检查通过 → 恒 `true`）。
- `expect` 给出且不符：`HASH_MISMATCH`（exit 6）+ `data = {rebuilt_hash, expected}`。
- 包内不完整（任何 `verify` 失败）：**先按 `verify` 口径报错**（含 `failed` 定位或各自 `code`），不到比较阶段。

**成功返回体（`BUNDLE_OK`，exit 0）**

| # | 字段 | 类型 | 说明 |
|---|---|---|---|
| 1 | `rebuilt_hash` | string | 由 `World::from_payload` 重建的 `world.hash()`（内存副本） |
| 2 | `expected` | string | **仅给出 `--expect` 时存在**（`skip`）；值为用户传入串 |
| 3 | `matched` | bool | 见上判据（成功恒 `true`） |
| 4 | `event_count` | 整数 | `len(events)` |
| 5 | `asset_count` | 整数 | `len(asset_manifest.assets)` |
| 6 | `world_schema_version` | 整数 | 包内值 |
| 7 | `isolated` | bool | 恒 `true`（表示零文件写、内存副本，`A-F5-12`） |

---

## 五、成功/失败返回体形态与输出通道

### 5.1 输出通道分工（沿用 `output.rs`，零改动）

| 通道 | 成功 | 失败 |
|---|---|---|
| stdout | `{ok:true, code:"ASSET_OK"|"BUNDLE_OK", data:{…}, error:null}` | `{ok:false, code, data:null|{…}, error:"…"}` |
| stderr | 空 | `fail_error`/`fail_data` 均额外 `eprintln!("{code}")`；clap 解析错误走 clap 默认（stderr、exit 2、非 JSON 包装） |
| 退出码 | 0 | `VlimoError::exit_code()`（见 §七） |

- **`--json` 恒为默认**；`--pretty` 仅排版 stdout（`A-75-14`）。
- 新命令**不新增** stdout 键、**不新增** `ok`/`code`/`data`/`error` 之外的顶层键。

### 5.2 成功 `data` 键序总表（冻结，`A-75-05`）

| 命令 | 成功码 | `data` 键序（声明序） | 可选键 |
|---|---|---|---|
| `asset import` | `ASSET_OK` | `asset_id, kind, sha256, byte_len, asset_schema_version, format_digest, deduped, cmd_id?, status, world_hash, assets_dir` | `cmd_id`（非去重命中时省略） |
| `asset list` | `ASSET_OK` | `asset_count, assets[]`（元素 `node_id, kind, sha256, byte_len, asset_schema_version, blob_present`） | 无 |
| `asset export` | `ASSET_OK` | `asset_id, kind, sha256, byte_len, out, verified` | 无 |
| `asset manifest` | `ASSET_OK` | `manifest_hash, asset_count, source_hash, world_schema_version, manifest_schema_version, format_version, out, manifest` | 无 |
| `bundle export` | `BUNDLE_OK` | `bundle_hash, manifest_hash, world_schema_version, source_hash, event_count, asset_count, bundle_bytes, out, format_version, bundle_schema_version` | 无 |
| `bundle verify` | `BUNDLE_OK` | `verified, bundle_hash, manifest_hash, asset_count, event_count, world_schema_version, checks{…}` | 无 |
| `bundle replay` | `BUNDLE_OK` | `rebuilt_hash, expected?, matched, event_count, asset_count, world_schema_version, isolated` | `expected`（未给 `--expect` 时省略） |

### 5.3 成功体示例（**全部哈希为占位符：示意，非黄金值、禁作 `GH-F5-*` 回填**）

`asset import`（首次导入，**示意**）：
```jsonc
{ "ok": true, "code": "ASSET_OK", "error": null, "data": {
  "asset_id": "n1",
  "kind": "gltf",
  "sha256": "0x…",                                  // 占位：64 位小写 hex，示意非黄金值
  "byte_len": 512,
  "asset_schema_version": 1,
  "format_digest": { "format": "gltf", "scenes": 1, "nodes": 2, "meshes": 1, "accessors": 3, "buffers": 1 },
  "deduped": false,
  "cmd_id": "c1",
  "status": "PENDING",
  "world_hash": "0x…",                              // 占位
  "assets_dir": "./w/.vibeloom/assets"
}}
```

`asset import`（**去重命中**，`cmd_id` 键省略；**示意**）：
```jsonc
{ "ok": true, "code": "ASSET_OK", "error": null, "data": {
  "asset_id": "n1", "kind": "gltf", "sha256": "0x…", "byte_len": 512,
  "asset_schema_version": 1,
  "format_digest": { "format": "gltf", "scenes": 1, "nodes": 2, "meshes": 1, "accessors": 3, "buffers": 1 },
  "deduped": true, "status": "APPLIED", "world_hash": "0x…", "assets_dir": "./w/.vibeloom/assets"
}}
```

`asset list`（**示意**）：
```jsonc
{ "ok": true, "code": "ASSET_OK", "error": null, "data": {
  "asset_count": 2,
  "assets": [
    { "node_id": "n1", "kind": "gltf", "sha256": "0x…", "byte_len": 512,
      "asset_schema_version": 1, "blob_present": true },
    { "node_id": "n3", "kind": "png",  "sha256": "0x…", "byte_len": 67,
      "asset_schema_version": 1, "blob_present": true }
  ]
}}
```

### 5.4 失败体示例（形状唯一，`A-75-03`）

**① 无 `data`（默认，`fail_error`）——示例：`--kind` 非法**
```jsonc
{ "ok": false, "code": "ERR_PARAM_TYPE", "data": null, "error": "ERR_PARAM_TYPE" }
```

**② 带 `data`（`fail_data`）——`bundle verify` 检出篡改**
```jsonc
{ "ok": false, "code": "HASH_MISMATCH",
  "data": { "verified": false, "failed": "blob:<0x…>" },   // 占位 sha256
  "error": "bundle asset digest mismatch" }
```
**③ `bundle replay --expect` 不符**
```jsonc
{ "ok": false, "code": "HASH_MISMATCH",
  "data": { "rebuilt_hash": "0x…", "expected": "0x…" },     // 占位
  "error": "rebuilt hash does not match --expect" }
```
**④ `asset export` / `asset manifest` 的 blob 级摘要失败**
```jsonc
{ "ok": false, "code": "HASH_MISMATCH",
  "data": { "failed": "blob:<0x…>" },
  "error": "asset blob digest mismatch" }
```

> 除上述 3 类外，**任何**失败一律 `data: null`（含 L0 文件层、L1 结构/规范化层、写盘失败、pending 阻断等）。`error` 文本为一行业务描述，**不含绝对路径、环境变量、主机名**。

### 5.5 文件级 JSON 契约示例（**占位符，非黄金值**）

**manifest 文件（7 顶层键 + 7 子键，单行 + 末尾一个 LF）**
```jsonc
{"format_version":1,"manifest_schema_version":1,"world_schema_version":4,"source_hash":"0x…","asset_count":1,"assets":[{"node_id":"n1","kind":"gltf","sha256":"0x…","byte_len":512,"asset_schema_version":1,"blob":"assets/<64hex占位>","format_digest":{"format":"gltf","scenes":1,"nodes":2,"meshes":1,"accessors":3,"buffers":1}}],"manifest_hash":"0x…"}
```
- 约束：键序固定为上列声明序；无缩进；文件内无第二个 `0x0A`；**不含**时间戳 / 绝对路径 / 主机名 / `render_settings`（`docs/74 §6.3`）。
- 无资产（空账本）：`"asset_count":0,"assets":[]`（合法）。

**bundle 文件（10 顶层键；巨大的 base64 用省略标注）**
```jsonc
{"format_version":1,"bundle_schema_version":1,"world_schema_version":4,
 "snapshot":{"format_version":1,"encoding":"base64","data":"<base64(VLSNAP1 字节)，此处省略>"},
 "events":[{"seq":1,"event_type":"TXN_APPLIED","tick":1,"cmd_ids":["c1","c2","c3"],"input_digest":"0x…","affected_nodes":["n1","n2","n3"],"validate_result":"PASS","hash_before":"0x…","hash_after":"0x…","restore_source_sid":null,"chain_hash":"0x…"}],
 "event_chain_head":"0x…",
 "asset_manifest":{ /* 即 §5.5 的 manifest 对象（含 manifest_hash） */ },
 "assets":[{"sha256":"0x…","byte_len":512,"encoding":"base64","data":"<base64(blob 字节)，此处省略>"}],
 "render_settings":{"backend_hint":"auto","background":[0,0,0]},
 "bundle_hash":"0x…"}
```
- 键序固定；`render_settings` 可缺省（verify 侧缺省时 DTO 为 `None`，规范化后**无该键**，`docs/74 FZ-74-05`）；
- `events[].restore_source_sid` 是**全 DTO 唯一允许的 `null`**（`EventJson` 无 `skip` → 恒 11 键）；
- `assets[]` 按 `sha256` 升序去重（`len ≤ asset_count`）。

### 5.6 只读命令不触碰 `--world` 的实现约束（可静态检查）

```rust
// cli/vloom/src/commands/bundle.rs（契约，不写实现）
fn verify_cmd(bundle: &Path, pretty: bool) -> ! {
    // 允许：参数解析 → std::fs::metadata/read(bundle)（只读 --bundle）→ 自由函数 → succeed/fail_*
    // 禁止：crate::commands::open(..) / Contract::open(..) / Contract::init*（→ 结构上不可能触碰 --world）
    //       任何 std::fs::write / File::create（→ 零写）
}
```

> **接口形态定稿（`A-75-17` 的可实现形式）**：`vibeloom-contract` 除两个 trait 外，另导出两个**自由函数**
> `pub fn verify_bundle_bytes(bundle: &[u8]) -> Result<BundleReport, VlimoError>` 与
> `pub fn replay_bundle_bytes(bundle: &[u8], expect: Option<&LogicalHash>) -> Result<ReplayReport, VlimoError>`。
> `Contract::bundle_verify` / `Contract::bundle_replay` 单行委托它们（`impl` 体内**零 `self.`**）。
> CLI 的 `verify`/`replay` 直接调用自由函数 → **结构上不可能触碰 `--world`**。
> `bundle_export` 仍需世界（读 `self.world`/`self.events`）→ 由 CLI 调 `crate::commands::open` 后再调 `BundleApi::bundle_export`。

---

## 六、参数 / 边界 / 错误映射总表

### 6.1 EX-F5-01..14 → 命令 / code / exit / data

| EX | 场景 | 触发命令 | code（disc） | exit | data |
|---|---|---|---|---|---|
| **EX-F5-01** | 格式非法 / 解析失败 | `asset import` | `ERR_SCHEMA_INVALID`（0） | 2 | `null` |
| **EX-F5-02** | 未知/不支持格式（`.glb`、未知扩展名、无 `--kind`）；`--kind` 非法 | `asset import` | `ERR_SCHEMA_INVALID` / `ERR_PARAM_TYPE`（3） | 2 | `null` |
| **EX-F5-03** | glTF 不自包含 / 版本非 `2.x` | `asset import` | `ERR_SCHEMA_INVALID` | 2 | `null` |
| **EX-F5-04** | PNG 容器损坏（CRC/缺 chunk/尾随/IHDR 越界/截断） | `asset import` | `ERR_SCHEMA_INVALID` | 2 | `null` |
| **EX-F5-05** | 超限（单资产/数量/manifest/bundle/chunks） | `asset import`/`asset manifest`/`bundle export`/`bundle verify`/`asset list`（注：`list` 无阈值判定） | `BUDGET_EXCEEDED`（6） | 3 | `null` |
| **EX-F5-06** | 节点不存在 / 非 Asset 节点 | `asset export` | `ERR_NODE_NOT_FOUND`（2） / `ERR_PARAM_TYPE` | 2 | `null` |
| **EX-F5-07** | blob 缺失 / 不可读 / 符号链接 / 非普通文件 | `asset export`/`asset manifest`/`bundle export` | `RESTORE_FAIL`（9） | 5 | `null` |
| **EX-F5-08** | blob / manifest / bundle 被篡改 | `asset export`/`asset manifest`/`bundle export`/`bundle verify`/`bundle replay` | `HASH_MISMATCH`（10） | 6 | `{failed:"blob:<0x…>"}`（`asset` 组）／`{verified:false, failed:"…"}`（`verify`/`replay`）／`null`（`bundle export`） |
| **EX-F5-09** | 导出包不完整（存在 pending） | `bundle export` | `VALIDATE_FAIL`（8） | 4 | `null`（不带 `failed`，见 §6.2 补充行） |
| **EX-F5-10** | 路径越界 / 读取目标为目录 | 三处 `--out`、`--file`、`--bundle` | `ERR_PARAM_TYPE`（3） / `RESTORE_FAIL`（`--bundle`） | 2 / 5 | `null` |
| **EX-F5-11** | 产物写失败 | 三处 `--out` | `PERSIST_FAIL`（12） | 1 | `null` |
| **EX-F5-12** | schema 版本不匹配 | `asset import`（sv<4）/ `asset manifest`、`bundle export`（版本字段）/ `bundle verify`、`replay`（包内版本字段） | `ERR_SCHEMA_VERSION_UNSUPPORTED`（17） | 2 | `null` |
| **EX-F5-13** | `replay` 哈希不符 | `bundle replay` | `HASH_MISMATCH` | 6 | `{rebuilt_hash, expected}` |
| **EX-F5-14** | 空账本 / 无资产 | `asset list`/`asset manifest`/`bundle export` | **成功** `ASSET_OK`/`BUNDLE_OK` | 0 | — |

### 6.2 未列在 EX 但必须定义的 5 行（`A-75-19`）

| 触发 | 命令 | code | exit | data | 说明 |
|---|---|---|---|---|---|
| 文件 0 字节 | `asset import` / `bundle verify` / `bundle replay` | `ERR_SCHEMA_INVALID` | 2 | `null` | 空字节既非资产也非合法 JSON |
| `--expect` 格式非法 | `bundle replay` | `ERR_PARAM_TYPE` | 2 | `null` | 严格 `^0x[0-9a-f]{64}$` |
| `bundle export` 存在 pending（EX-F5-09） | `bundle export` | `VALIDATE_FAIL` | 4 | **`null`**（不带 `failed`） | EX-F5-09 只要求 `VALIDATE_FAIL`；`failed` 定位属 `verify`/`replay`（`A-75-02` 的 6 项 `checks` 不含 pending） |
| L1 结构/规范化失败 | `bundle verify` / `bundle replay` | `ERR_SCHEMA_INVALID` | 2 | `null` | 结构层不给 locator（与 `docs/74 §8.1` 层次一致） |
| `VLSNAP1` 容器失败 | `bundle verify` / `bundle replay` / `bundle export` | `RESTORE_FAIL` | 5 | `null` | 容器层不属于 6 项 `checks`（`checks.snapshot_hash` 只比重建 hash） |

### 6.3 边界总表（逐条可测；与 `docs/74 §9.4` 一一对应）

| # | 边界 | 命令 | 期望 |
|---|---|---|---|
| 1 | `byte_len = 8_388_608` / `8_388_609` | `asset import` | 合法 / `BUDGET_EXCEEDED`（exit 3） |
| 2 | 已应用 `Asset` = 256 → 再 import（新内容） | `asset import` | `BUDGET_EXCEEDED` |
| 3 | 已应用 `Asset` = 256 → 再 import（**同内容**） | `asset import` | **去重命中** `ASSET_OK` + `deduped:true`（不新增节点，不受数量上限阻断） |
| 4 | manifest 序列化 > 1 MiB | `asset manifest` | `BUDGET_EXCEEDED`（不写文件） |
| 5 | bundle 序列化 > 32 MiB（含预检） | `bundle export` | `BUDGET_EXCEEDED`（不写文件、无 `.tmp`） |
| 6 | `--bundle` 文件 = 33_554_432 / 33_554_433 | `bundle verify` | 处理 / `BUDGET_EXCEEDED` |
| 7 | PNG `chunks` = 4096 / 4097 | `asset import` | 合法 / `BUDGET_EXCEEDED` |
| 8 | 空账本（无 Asset 节点，sv=4） | `asset list`/`manifest`/`bundle export` | 成功，`asset_count: 0`、`assets: []` |
| 9 | v1~3 世界空账本 | `asset list`/`manifest`/`bundle export` | 成功，`world_schema_version` 如实写 1/2/3 |
| 10 | `--world` 未 init（无 `.vibeloom/`） | `asset list` | 成功，空账本；**不创建任何目录** |
| 11 | `--id` 指向 `Box` 节点 | `asset export` | `ERR_PARAM_TYPE` |
| 12 | 三处 `--out` = `<world>/.vibeloom/x`、`= <world>/.vibeloom`、`<world>/.vibeloom/../.vibeloom/x` | 对应命令 | `ERR_PARAM_TYPE`（exit 2） |
| 13 | `--out` 位于软链指向 `.vibeloom` 的目录内 | 对应命令 | `ERR_PARAM_TYPE`（`canonicalize` 口径命中前缀） |
| 14 | `--out` = 已存在目录 | 对应命令 | `PERSIST_FAIL`（exit 1） |
| 15 | `events: []` + `event_chain_head` = 64 个 `'0'` | `bundle verify` | 合法（`event_chain` 为 `true`） |
| 16 | `events: []` + `event_chain_head` 非零 | `bundle verify` | `HASH_MISMATCH` + `failed:"event_chain"` |
| 17 | 复制的 bundle 去掉 `render_settings` 键（其余不变） | `bundle verify` | **合法**（`bundle_hash` 不含它；L1-6 以 DTO 的 `None` 复现无该键字节） |
| 18 | 复制的 bundle 改 `render_settings.backend_hint = "webgpu"` 并**重算 `bundle_hash` 为原值**（不改 hash 字段） | `bundle verify` | 合法（`render_settings` 不入哈希）；**若**同时改了 `bundle_hash` 声明值 → `HASH_MISMATCH`/`bundle_hash` |
| 19 | 复制的 bundle 改 `render_settings.backend_hint = "vulkan"` | `bundle verify` | `ERR_SCHEMA_INVALID`（词表） |
| 20 | 复制的 bundle 改 `background = [0,0,256]` | `bundle verify` | `ERR_SCHEMA_INVALID` |
| 21 | 大写 hex（`"0xE3B0…"`） | `bundle verify` / `--expect` | `ERR_SCHEMA_INVALID` / `ERR_PARAM_TYPE` |
| 22 | 缩进 2 空格的美化 bundle | `bundle verify` | `ERR_SCHEMA_INVALID`（L1-6） |
| 23 | bundle 末尾少 LF / 多一个 LF / CRLF | `bundle verify` | `ERR_SCHEMA_INVALID`（L1-6） |
| 24 | 同一 bundle 内 `assets[]` 未按 `sha256` 升序 | `bundle verify` | `ERR_SCHEMA_INVALID`（L1-8） |
| 25 | `bundle.assets` 含 manifest 未引用项 | `bundle verify` | `ERR_SCHEMA_INVALID`（L1-9） |
| 26 | 重复键（同对象两个 `"bundle_hash"`） | `bundle verify` | `ERR_SCHEMA_INVALID`（见 §八.2） |

### 6.4 JSON 解析严格性（唯一归因表，`A-75-08`）

| 输入特征 | 归因层 | 结果 | 备注 |
|---|---|---|---|
| 非法 UTF-8 / BOM | L1-2 | `ERR_SCHEMA_INVALID` | `serde_json` 不接受 BOM |
| 非法 JSON / 顶层非 object | L1-2 | `ERR_SCHEMA_INVALID` | — |
| 递归深度超 `serde_json` 默认上限 | L1-2 | `ERR_SCHEMA_INVALID` | **禁** `disable_recursion_limit` |
| 未知字段 / 缺字段 / 多键 | L1-3 | `ERR_SCHEMA_INVALID` | 键集合闭合（`docs/74 §12` schema `additionalProperties:false` 同口径） |
| 类型错（字符串当整数等） | L1-4 | `ERR_SCHEMA_INVALID` | — |
| **浮点 token**（`1.0`） | L1-4（整数判定）+ L1-6 | `ERR_SCHEMA_INVALID` | `serde_json` 会接受 `1.0`；双重拦（`docs/74 FZ-74-03`） |
| 整数越界（`u32`/`i64` 域外） | L1-4 | `ERR_SCHEMA_INVALID` | — |
| hex 大写 / 缺 `0x` / 长度不符 | L1-4 | `ERR_SCHEMA_INVALID` | **必须正则前置**，不得只依赖 `LogicalHash::from_hex`（其 `from_str_radix` 容忍大写，`docs/74 FZ-74-07`） |
| **重复键** | L1-6（生效） | `ERR_SCHEMA_INVALID` | `serde_json` 默认「后者覆盖且不报错」；重序列化后只剩一键 → 与原字节不等 → 被 L1-6 拒（**不另设**重复键检测器，避免第二判据源） |
| 键重排 / 缩进 / 多余空格 | L1-6 | `ERR_SCHEMA_INVALID` | — |
| CRLF / 多 LF / 无 LF | L1-6 | `ERR_SCHEMA_INVALID` | 规范化字节恒以单个 `0x0A` 结束 |
| 非 ASCII 转义差异（`\u00e9` vs 原字符） | L1-6 | `ERR_SCHEMA_INVALID` | 本项目字符串全 ASCII；仍由字节比对兜住 |
| `null` 出现在 `restore_source_sid` 之外 | L1-3/L1-4 | `ERR_SCHEMA_INVALID` | 唯一允许 `null` 的位置（`docs/74 §6.3`） |
| base64 非严格（长度/字母表/填充/尾位） | L1-5 | `ERR_SCHEMA_INVALID` | `encode(decode(s)) == s` 一条规则覆盖 |
| `events[].seq` 不连续 | L1-8 | `ERR_SCHEMA_INVALID` | 必须 `1..n` |

> **F5 无 JSON 命令行输入参数**：资产侧 `--file` 是原始文件字节（`.gltf` 内部为 JSON 但由 `gltf` 解析器处理，失败归 `ERR_SCHEMA_INVALID`），唯一以 JSON 契约输入的通道是 `--bundle`。

---

## 七、只读与确定性断言清单（契约化，逐条可脚本化）

对下列**每一条**只读命令：`asset list`、`asset export`、`asset manifest`、`bundle verify`、`bundle replay` —— 调用前后必须**逐项不变**（任一变化即断言失败）：

| # | 断言项 | 取值方式 |
|---|---|---|
| R1 | `<world>/.vibeloom/world.bin` 字节（sha256） | `sha256sum` |
| R2 | `<world>/.vibeloom/events.log` 字节（sha256）与**行数** | `sha256sum` + `wc -l` |
| R3 | 逻辑哈希 | `vloom hash --world <w>` 输出 `data.hash` |
| R4 | `tick` / `rng.state` / `eval_mode` | `vloom graph --format json` 或 `query`（三者可从 `snapshot` 或既有只读面读取；断言用「调用前后 `hash` 相同」的等价形式亦可） |
| R5 | `pending_commands` 条数 | 由 `world.bin` 反解或「`hash` 相同」间接证明 |
| R6 | `assets/` 目录**文件列表与每个文件字节** | `ls -1` + `sha256sum`（缺目录时断言"目录仍不存在"） |
| R7 | `<bundle>` 文件（`bundle verify`/`replay`）sha256 | `sha256sum` |
| R8 | `<world>` 目录树（除上述）无新增文件（含 `.tmp-*`） | `find` 前后 diff |

补充断言（确定性）：

| # | 断言 | 判据 |
|---|---|---|
| D1 | 两次 `asset manifest`（不同 `--out`）字节相同 | 两文件 sha256 相等 |
| D2 | 两次 `bundle export`（不同 `--out`）字节相同 | 两文件 sha256 相等 |
| D3 | `canonical_json(data.manifest)+"\n"` == `asset manifest --out` 文件 | 见 `A-75-13`（用紧凑重序列化，不受 `--pretty` 影响） |
| D4 | `--pretty` 不改变任何写盘字节 | 加/不加 `--pretty` 两次导出文件 sha256 相等 |
| D5 | `render_settings` 变化不改变 `bundle_hash` | 改后重算 `bundle_hash` 相同（单测，`docs/74 FV-F5-11`） |
| D6 | `bundle verify` 不改 `bundle` 文件、不建临时文件 | R7 + `find /tmp -name '*.tmp-*'` 无新增（或用 `strace -f -e trace=openat,creat,unlink` 可选手工验证） |
| D7 | `asset export` 输出与原文件**逐字节相同** | `cmp` + `sha256sum` 三处相等（AC-F5-07） |
| D8 | 只读命令**不消费预算** | 只读命令不产生 pending/事件（R2/R5）；`--budget 1` 下连续多次只读仍成功（不占额度） |
| D9 | `asset import` 失败零残留 | 失败前后 `assets/` 列表相同、无 `.tmp-*`、`world.bin`/`events.log` 不变、无新 pending |
| D10 | `verify`/`replay` 成功 `checks` 全 `true` 且 `verified=true` | 输出断言 |

---

## 八、契约测试矩阵

### 8.1 库层（`vibeloom-asset` / `vibeloom-contract` 单测，`cargo test --workspace --locked`）

| TC-ID | 层/入口 | 输入或操作 | 期望（code / exit 等价断言） |
|---|---|---|---|
| `TC-F5-L-01` | `vibeloom-world::types` | `NodeType::Asset as u32`、`code_name()`、`from_code_name("asset")`、`min_schema_version()`、`input_ports()`、`param_names()` | `12` / `"asset"` / `Ok(Asset)` / `4` / `&[]` / 7 键序 `av,h0,h1,h2,h3,kind,len` |
| `TC-F5-L-02` | `vibeloom-world::world` | `SCHEMA_VERSION_SUPPORTED`、`DEFAULT_SCHEMA_VERSION`、`check_schema_version`（sv=1..4 × 旧节点/Asset） | `[1,2,3,4]` / `4` / sv<4 含 Asset → `SchemaVersionUnsupported`；sv=4 旧 12 类通过 |
| `TC-F5-L-03` | `vibeloom-world::types` | `validate_params(Asset, …)` 缺键/多键/`av=2`/`kind=3`/`kind=-1`/`len=0`/`len=8388609`/`h0=i64::MIN` | 前 7 项 `ParamType`；`h0` 极值合法 |
| `TC-F5-L-04` | `vibeloom-asset::refs` | `h_from_sha256` / `sha256_from_h` 双向（`sha256("")`、`sha256("abc")`）；`decode_asset_ref` 键集合 | 32B 恒等；键集合异常 → `ParamType` |
| `TC-F5-L-05` | `vibeloom-asset::{gltf,obj,png}` | 三类样例正例 + 负例（外部 URI、`1.0`、`.glb` 二进制、非 ASCII、CRC 篡改、截断、`IEND` 尾随、`w=0`、BD/CT 越界） | 计数与 `format_digest` 正确；负例 `SchemaInvalid` |
| `TC-F5-L-06` | `vibeloom-asset::store` | `write_blob` 首次 / 幂等 / 内容不符 / 目标为符号链接 / tmp 残留 | `created` 真 / 假 / `HashMismatch` / `RestoreFail` / 无残留 |
| `TC-F5-L-07` | `vibeloom-asset::manifest` | 构建 + 两次构建字节相等 + 字节恒等式（`docs/74 §6.4`）+ 排除项扫描 | 相等；恒等式成立；无时间戳/路径/主机名/`render_settings` |
| `TC-F5-L-08` | `vibeloom-asset::bundle` | 四关各一负例（G1..G4）+ 前置顺序（G1→G2→G3→G4，首个失败即返回） | 依次 `RestoreFail` / `HashMismatch` / `ValidateFail` / `RestoreFail` |
| `TC-F5-L-09` | `vibeloom-contract::asset` | `asset_import` 成功/去重/预算拒/数量拒 | `Ok`（`deduped=false`）/ `deduped=true`（无新 pending）/ `BudgetExceeded` / `BudgetExceeded` |
| `TC-F5-L-10` | `vibeloom-contract::asset` | `asset_ledger` 忽略 pending、排序、`blob_present` 判定 | 排序正确；pending 的 `NodeAdd(Asset)` 不出现在列表 |
| `TC-F5-L-11` | `vibeloom-contract::asset` | `asset_export_bytes` `id` 不存在 / 非 Asset / blob 不符 | `NodeNotFound` / `ParamType` / `HashMismatch` |
| `TC-F5-L-12` | `vibeloom-contract::asset` | `bundle_verify`/`bundle_replay` 的 `impl` 体静态断言 | 源码包含判定（由 `check_no_mut_world.sh` 承担）；单测断言 `verify_bundle_bytes` 在 `World` 不存在（未 init 目录）下仍可成功 |
| `TC-F5-L-13` | `vibeloom-asset::hash` | 域串长度/hex、跨域同输入不等、字段名互斥 | `26` / `18`；跨域摘要不等 |
| `TC-F5-L-14` | `vibeloom-asset::base64` | 编解码往返、严格解码负例（长度/字符/填充/尾位/换行） | 往返恒等；负例全 `SchemaInvalid` |

### 8.2 CLI 层（`cli/vloom/tests/f5_cli.rs` + `tests/qa/08_f5_asset_bundle.sh`）

| TC-ID | 命令 | 输入/操作 | 期望 |
|---|---|---|---|
| `TC-F5-C-01` | `init` | `--schema-version 1/2/3/4`（默认） | 均成功；默认 `schema_version=4`；`5` → `ERR_SCHEMA_INVALID`/exit 2 且目录未创建 |
| `TC-F5-C-02` | `asset import` | gltf/obj/png 三类样例（§`docs/73 §8.6` 冻结字节） | `ASSET_OK`/0；`data` 11 键（`cmd_id` 存在）；`format_digest` 计数正确 |
| `TC-F5-C-03` | `asset import` | 同文件二次导入 | `ASSET_OK`；`deduped=true`；`status="APPLIED"`；`cmd_id` **键不存在**；`world_hash` 不变 |
| `TC-F5-C-04` | `asset import` | 外部 `uri` / `asset.version=1.0` / 非 ASCII OBJ / PNG CRC 篡改 / `IEND` 尾随 | 各 `ERR_SCHEMA_INVALID`/2；`assets/` 无新增、无 `.tmp`、`hash` 不变 |
| `TC-F5-C-05` | `asset import` | `--kind` 非法（`GLTF`/`dae`/空） | `ERR_PARAM_TYPE`/2 |
| `TC-F5-C-06` | `asset import` | `--kind gltf` + `.obj` 文件（冲突） | `ERR_SCHEMA_INVALID`/2 |
| `TC-F5-C-07` | `asset import` | `--file` 目录 / 不存在 / 空文件 | `ERR_PARAM_TYPE`/2 / `ERR_PARAM_TYPE`/2 / `ERR_SCHEMA_INVALID`/2 |
| `TC-F5-C-08` | `asset import` | `.glb` 文件（无 `--kind`） | `ERR_SCHEMA_INVALID`/2 |
| `TC-F5-C-09` | `asset import` | v3 世界 | `ERR_SCHEMA_VERSION_UNSUPPORTED`/2，零副作用 |
| `TC-F5-C-10` | `asset import` | 8 MiB+1 文件 / PNG chunks 4097 / 256 节点后再导新资产 | 各 `BUDGET_EXCEEDED`/3 |
| `TC-F5-C-11` | `asset list` | 三类导入 + 1 条 pending `node add --type asset` | `asset_count=3`；排序 `(sha256,node_id)`；不含 pending 节点；`blob_present=true`；无 `format_digest` 键 |
| `TC-F5-C-12` | `asset export` | `--id n1 --out /tmp/x.gltf` | `ASSET_OK`/0；`verified=true`；输出与原文件 `sha256` 相等；`cmp` 逐字节相等；**无末尾 LF 追加** |
| `TC-F5-C-13` | `asset export` | `--id n99` / `--id <Box 节点>` / 删除 blob 后导出 / 篡改 blob 后导出 | `ERR_NODE_NOT_FOUND`/2 / `ERR_PARAM_TYPE`/2 / `RESTORE_FAIL`/5 / `HASH_MISMATCH`/6 + `data.failed="blob:<0x…>"` |
| `TC-F5-C-14` | 三处 `--out` | `<world>/.vibeloom/x`、`<world>/.vibeloom`、`<world>/.vibeloom/../.vibeloom/x`、软链指向 `.vibeloom` 的目录 | 全 `ERR_PARAM_TYPE`/2，零写 |
| `TC-F5-C-15` | 三处 `--out` | 已存在目录 / 父目录不存在 | `PERSIST_FAIL`/1，无 `.tmp` 残留，原目标字节不变 |
| `TC-F5-C-16` | `asset manifest` | 两次导出 + 字段扫描 + `data.manifest` 比对 | 两文件字节相同；`manifest_hash` 相同；无时间戳/绝对路径/主机名/`render_settings`；`canonical_json(data.manifest)+"\n"` == 文件 |
| `TC-F5-C-17` | `bundle export` | 正常世界（3 资产 + 2 事件） | `BUNDLE_OK`/0；`bundle_bytes` == 文件实际字节；`event_count/asset_count` 正确；两次字节相同 |
| `TC-F5-C-18` | `bundle export` | 存在 pending | `VALIDATE_FAIL`/4，无文件、无 `.tmp` |
| `TC-F5-C-19` | `bundle export` | 篡改 events.log 使其链断（不改 world） | `HASH_MISMATCH`/6 |
| `TC-F5-C-20` | `bundle verify` | 正常包 | `BUNDLE_OK`/0；`verified=true`；`checks` 6 键**按冻结输出键序**全 `true` |
| `TC-F5-C-21` | `bundle verify` | 改 blob 字节 / 改 manifest 条目 / 改 `events[1].chain_hash` / 改 `bundle_hash` 声明值 | 各 `HASH_MISMATCH`/6 + `failed` 分别 `blob:<0x…>` / `manifest_hash` / `event_chain` / `bundle_hash`；`data.verified=false` |
| `TC-F5-C-22` | `bundle verify` | 删 `render_settings` 键 | `BUNDLE_OK`/0（合法） |
| `TC-F5-C-23` | `bundle verify` | 美化缩进 / CRLF / 少 LF / 多 LF / 大写 hex / 重复键 / 多键 | 各 `ERR_SCHEMA_INVALID`/2 |
| `TC-F5-C-24` | `bundle verify` | `--bundle` 不存在 / 目录 / 0 字节 / 32 MiB+1 | `RESTORE_FAIL`/5 / `RESTORE_FAIL`/5 / `ERR_SCHEMA_INVALID`/2 / `BUDGET_EXCEEDED`/3 |
| `TC-F5-C-25` | `bundle verify` | **在未 init 目录**执行（`--world` 指向不存在路径） | 成功；`--world` 下不出现任何文件/目录（`A-75-17`） |
| `TC-F5-C-26` | `bundle replay` | 正常包（无 `--expect`） | `BUNDLE_OK`/0；`matched=true`；`expected` 键**不存在**；`isolated=true`；`rebuilt_hash == GH-F5-04`（回填后） |
| `TC-F5-C-27` | `bundle replay` | `--expect <正确 hash>` / `--expect <错误 hash>` | 成功且 `expected` 键存在 / `HASH_MISMATCH`/6 + `data={rebuilt_hash, expected}` |
| `TC-F5-C-28` | `bundle replay` | `--expect` 非 `^0x[0-9a-f]{64}$`（大写、无前缀、63 位） | `ERR_PARAM_TYPE`/2 |
| `TC-F5-C-29` | 只读命令 5 条 | 每条前后按 §七 R1~R8 断言 | 全项不变；无 `.tmp-*`；无新事件/pending |
| `TC-F5-C-30` | `--pretty` | 加/不加 `--pretty` 各跑一次 `asset manifest` 与 `bundle export` | 写盘字节相同（D4）；stdout 仅缩进不同 |
| `TC-F5-C-31` | `verify` | `--scenario f5-asset-bundle` | `ok:true`；`code="REPLAY_MATCH"`；exit 0；`data.passed=true` |
| `TC-F5-C-32` | 旧命令回归 | `node add --type asset --params …`（v4 世界）与 v3 世界 | 前者 `QUEUED`（沿用既有 `QUEUED`），后者 `ERR_SCHEMA_VERSION_UNSUPPORTED`/2 |
| `TC-F5-C-33` | 计数与兼容 | 23 条旧叶命令参数不变；4 个旧 + 1 个新共 5 个 verify 场景 | 全 `passed=true`；`test -f` 无新增顶层命令 |
| `TC-F5-C-34` | Web | `SUPPORTED_WORLD_SCHEMA_VERSIONS` 含 4、文案 `v1~4`、含 Asset 的世界 `preview` 导出可被 Web 加载 | 常量/文案断言通过；`render_items` 仅 `Box` |

### 8.3 AC-F5-01..27 ↔ 用例映射（评审可逐条勾）

| AC | 覆盖用例 |
|---|---|
| AC-F5-01 | `TC-F5-C-01`、`TC-F5-L-02` |
| AC-F5-02 | `TC-F5-L-01/02/03`、`TC-F5-C-09/32` |
| AC-F5-03 | `TC-F5-L-05`、`TC-F5-C-02/04/06/08` |
| AC-F5-04 | `TC-F5-L-05`、`TC-F5-C-02/04` |
| AC-F5-05 | `TC-F5-L-05`、`TC-F5-C-02/04` |
| AC-F5-06 | `TC-F5-L-06/09`、`TC-F5-C-03/10` |
| AC-F5-07 | `TC-F5-C-12`、`TC-F5-L-11` |
| AC-F5-08 | `TC-F5-L-07`、`TC-F5-C-16` |
| AC-F5-09 | `TC-F5-C-17/20/26/27` |
| AC-F5-10 | `TC-F5-C-34` |
| AC-F5-11 | `TC-F5-L-13` + 静态门禁 `check_projection_whitelist.sh` |
| AC-F5-12 | `TC-F5-L-04`、`TC-F5-C-13` |
| AC-F5-13 | `TC-F5-L-07`、`TC-F5-C-16` + 旧 `GH-F4-*` 回归 |
| AC-F5-14 | `TC-F5-L-13`、`TC-F5-L-04` |
| AC-F5-15 | `TC-F5-C-25/29` |
| AC-F5-16 | `TC-F5-C-14/15`、`TC-F5-L-06` |
| AC-F5-17 | `TC-F5-L-01` + `docs/74 §3.5` 零新增判别式清单 |
| AC-F5-18 | `gen_gh_f5.py --check`（§8.5）+ `TC-F5-C-26` |
| AC-F5-19 | `TC-F5-C-33` + `release_smoke.sh` |
| AC-F5-20 | 3 个静态门禁 + `cargo test --workspace --locked` + `tests/qa/01~08` + `node --test web/tests/sampler.test.mjs` |
| AC-F5-21 | 注入缺陷 6 条（`docs/74 §13.3`）→ 对应 `TC-F5-C-21/23/29/14/16/33` |
| AC-F5-22 | `git diff --stat` 范围审查（无像素解码/`.glb`/Web 新页面） |
| AC-F5-23 | `TC-F5-C-31` + 双端一致回填记录 |
| AC-F5-24 | `TC-F5-C-33` |
| AC-F5-25 | `docs/76`、发布说明、`tests/data/f5_sample.*`、`tests/golden/gh_f5.json`、README/`docs/01`/`docs/61` 同步 |
| AC-F5-26 | §8.1~§8.3 全表通过（DoD 六项） |
| AC-F5-27 | 不以任何未实测性能值作判据（用例中无性能阈值断言） |

### 8.4 `verify --scenario f5-asset-bundle` 步骤与校验点（`docs/72 §8.1`、`docs/73 §8.5`、`docs/74 §11.2`）

| 步 | 动作 | 校验点 |
|---|---|---|
| V-F5-01 | 在 `std::env::temp_dir()` 下建临时目录 `tmp`，`Contract::init_with_schema_version(tmp, 0, 4)` | 空 v4 世界 hash == `GH-F5-00` |
| V-F5-02 | 内联构造三类样例字节（`docs/73 §8.6`）写入 `tmp` 之外的样例文件 | 三份字节逐字节等于冻结样例（png 恰 `67 B`、3 chunk）；三类 `sha256` 与 `byte_len` 与后续回执一致 |
| V-F5-03 | `asset_import` ×3（gltf → obj → png） | 三次 `Ok`；`deduped=false`；`status=PENDING`；`asset_id` 预测为 `n1/n2/n3` |
| V-F5-04 | 再次 `asset_import` gltf | `deduped=true`、`status=APPLIED`、`asset_id=="n1"`、无新 pending、`world.hash()` 不变 |
| V-F5-05 | `step --ticks 1` | `hash == GH-F5-01`；`asset list` `asset_count==3` |
| V-F5-06 | `asset_ledger` / `asset_manifest` | 排序 `(sha256,node_id)`；两次字节相同；`manifest_hash == GH-F5-02`；无时间戳/路径/主机名/`render_settings` |
| V-F5-07 | `bundle_export` | `bundle_hash == GH-F5-03`；两次字节相同；`bundle_bytes == len` |
| V-F5-08 | `bundle_verify` | `verified=true`、`checks` 6 项全 `true` |
| V-F5-09 | `bundle_replay(None)` / `(Some(GH-F5-01))` | `rebuilt_hash == GH-F5-04 == GH-F5-01`；两次 `matched=true` |
| V-F5-10 | 零写断言（R1~R8） | 步骤 V-F5-06..09 前后全部不变（含 `assets/` 列表与 bundle 文件 sha） |
| V-F5-11 | 负例矩阵（16 例，`docs/73 §8.5` 表；零副作用） | 16 个 `(code, exit, data形状)` 逐项命中 |
| V-F5-12 | 清理 `tmp` | 目录不存在 |

- 成功输出：`succeed("REPLAY_MATCH", data, pretty)`；`data` 含 `scenario:"f5-asset-bundle"`、`passed:true`、`gh_f5_00..04`（**回填后**为真实值）、`baseline`（7 项基线向量描述串）。
- 失败：`HASH_MISMATCH` → `fail_data("HASH_MISMATCH", …, {scenario, passed:false, expected, actual}, 6)`；`VALIDATE_FAIL` → `fail_data(…, {scenario, passed:false}, 4)`；其它 → `fail_error(e, pretty)`（与既有 `f4-readonly-preview` 场景同款）。

### 8.5 `scripts/gen_gh_f5.py` 职责与输出格式（**不写任何 hex**）

| 项 | 约定 |
|---|---|
| 独立性 | **不读取任何 Rust 产物**；只使用：本脚本内联的公式常量、冻结样例资产为主源自建字节（`S-F5-GLTF`/`S-F5-OBJ`/`S-F5-PNG`）、Python 标准库 `hashlib`/`json`/`struct`/`zlib` |
| 必须自算 | `GH-F5-00`（空 v4 世界逻辑哈希）、`GH-F5-01`（资产样例世界逻辑哈希）、`GH-F5-02`（`manifest_hash`）、`GH-F5-03`（`bundle_hash`）、`GH-F5-04`（= `GH-F5-01`） |
| 计算面 | 域串字节与长度；`LeU32` 前缀；`postcard(LogicalStateProjection)`（含 `CanonStr`/`BTreeMap`/`varint`/`LeI64` 口径，与 `gen_gh_f4.py` 同族）；`FormatDigest` 三键集合与计数；manifest canonical JSON（`ensure_ascii=False, separators=(",",":")`）；`h_from_sha256`/`sha256_from_h` |
| **`GH-F5-03` 的边界（`docs/73 A-F5-14`）** | `bundle.snapshot.data` 作为**不透明 base64 字符串**进 canonical JSON 预映像；但参考实现必须校验：严格 base64、`VLSNAP1` 魔数、`format_version(u32 LE)==1`、长度 ≥ 43、尾部 `SHA256(body)` == 尾部 32B；**不**重实现 `postcard(SnapshotPayload)` |
| 输出（stdout，JSON 单对象） | `{"gh_f5": {"00": "…", "01": "…", "02": "…", "03": "…", "04": "…"}, "constants": {"ASSET_MANIFEST_DOMAIN_SEP_LEN": 26, "ASSET_MANIFEST_DOMAIN_SEP_HEX": "…", "BUNDLE_DOMAIN_SEP_LEN": 18, "BUNDLE_DOMAIN_SEP_HEX": "…"}, "vectors": {"V-H-01": [...], "V-H-02": [...]}, "digests": {"gltf": {...}, "obj": {...}, "png": {...}}, "sample": {"byte_len": {...}, "sha256": {...}}}` |
| `--check <PATH...>` | 与给定 CLI 产物（manifest / bundle / scene）**逐字节**比对；不一致 → 非 0 退出并打印首个差异偏移 |
| 门禁 | 先与 Rust 实测**逐字符一致** → 才允许回填 `GH_F5_*` 常量与 `tests/golden/gh_f5.json` → 再跑 `--check` 复核；**禁预填、禁改公式/常量凑值** |

---

## 九、与既有 23 条叶命令的兼容性（零语义漂移）

| 项 | 结论 | 判据 |
|---|---|---|
| 计数口径 | 叶命令 **23 → 30**，顶层命令组 **18 → 20**（`A-F5-07`，取代 `docs/72 §8.2 C-6` 的「23→25」表述） | `vloom --help` 顶层子命令 20 个；`asset` 4 叶 + `bundle` 3 叶 |
| 旧 23 条叶命令 | **参数/默认值/返回体/成功码/退出码全部零改动** | `cli/vloom/tests/{p2,p3,f4}_cli.rs` 与 `tests/qa/01~07` 全绿 |
| `init` 默认值 | `--schema-version` 默认 `3 → 4`（**C-1 已登记**） | `TC-F5-C-01` |
| `init` 范围 | 接受 `1..=4`；`5`/`0`/`99` → `ERR_SCHEMA_INVALID` 且不建目录（**C-3：负向边界 4→5**） | `TC-F5-C-01` |
| 旧 `node add --type asset` | 现在可用（v4 世界），走既有 `QUEUED` 成功码，**不引入新码** | `TC-F5-C-32` |
| `query --kind` | 取值**不扩**；`node list --type asset` 通过既有 `parse_node_type` 可用 | `TC-F5-C-11` |
| `validate` | 规则集仍 11 条（V01 3 + P2 4 + P3 4），零新增 | `TC-F5-C-33` |
| `frame` / `export` / `preview` | 语义、参数、成功码（`FRAME_OK`/`EXPORT_OK`/`PREVIEW_OK`）零改动；`scene_hash`/`GH-F4-*` 零漂移 | `TC-F5-C-33/34` |
| `snapshot` / `replay` | 语义零改动（`bundle replay` 是另一条路径，不复用其 receipt） | `TC-F5-C-33` |
| 事件类型 / 命令类型 | 零新增 | `docs/74 §3.5` |
| 边界测试口径 | 4 处「4 被拒」断言改 `5`（`p3_schema.rs`、`p2_gates.rs`、`tests/qa/04`、`tests/qa/05`），**已登记 C-3** | 逐处 diff 复核 |

---

## 十、安全契约（接口视角）

| # | 面 | 契约 | 落点 |
|---|---|---|---|
| S1 | `--out` 路径守卫 | 复用 `guard_out_path(world_root, out)`（**零改动、零重复实现**）。语义逐条：① `out` 为空 → `ERR_PARAM_TYPE`；② `lex_normalize`（以 cwd 拼接相对路径、去 `.`、`..` 按栈弹）后若 `starts_with(lex_normalize(<world>/.vibeloom))` → 拒（含 `out` 恰等于该目录）；③ 若 `<world>/.vibeloom` 可 `canonicalize`：对 `out.parent()` 与（已存在的）`out` 分别 `canonicalize`，命中前缀 → 拒 | 三处 `--out`（`asset export`/`asset manifest`/`bundle export`） | 与 `preview` 同一实现；`guard_out_path` 文件内含 4 组已登记负例 |
| S2 | 守卫的**边界说明**（诚实） | `guard_out_path` 是「规范化后判前缀」而非「拒绝符号链接」：指向 `.vibeloom` **之外**的符号链接路径**允许**（不属于越界面）；指向 `.vibeloom` 的（父目录或目标）被 `canonicalize` 口径拦住 | §十.1 | 不夸大为"拒绝所有软链" |
| S3 | `--file` / `--bundle` 只读 | 仅 `metadata` + `read`；**不写、不 chmod、不 touch**；`--bundle` 数值体量先 `metadata` 预检再读 | §3.2/§4.3 | — |
| S4 | 资产库路径 | `read_blob`/`write_blob` 必须 `symlink_metadata` 判定「非符号链接 ∧ 普通文件」（`assets/` 目录自身同样判定）；`assets/` 下只认 `^[0-9a-f]{64}$` 文件名 | `vibeloom-asset::store` | 失败 → `RESTORE_FAIL` |
| S5 | 路径注入 | blob 路径只能由 `hex64(sha256)` 生成（`sha256` 是 `[u8;32]`，结构上不可能含 `/`、`..`）；`node_id` 白名单 `^[A-Za-z0-9_.:-]{1,256}$` | §6.1 / `docs/74 §6.2` | — |
| S6 | JSON 体量/递归 | `--bundle` `len ≤ 33_554_432`（读前预检）；`serde_json` 默认递归上限（禁 `disable_recursion_limit`） | §4.3/§6.4 | — |
| S7 | base64 严格 | `encode(decode(s)) == s` 一条规则；解码后长度由 `byte_len` 等式与 `VLSNAP1` 最短长度约束（不另设阈值，`docs/74 FZ-74-02`） | `vibeloom-asset::base64` | 失败 → `ERR_SCHEMA_INVALID` |
| S8 | 错误信息 | 不回显绝对路径、环境变量、主机名、用户名；`out`/`assets_dir` 只回显**用户自己传入**的串（`A-75-04`）；`error` 为一行稳定文本；判定以 `code` 为准 | §5.4/`A-75-09` | — |
| S9 | 无网络 | 不发起任何 socket/HTTP 请求；glTF 的 `data:` URI 载荷**不解码**（仅字符串前缀判定）；不取 `http(s):`/`file:`/相对路径 | `vibeloom-asset::gltf` | 违规 → `ERR_SCHEMA_INVALID` |
| S10 | 不解压/不解码 | PNG 只按 chunk 头跳跃 + CRC32；无 zlib/`flate2`；无像素解码（`INV-F5-15`） | `vibeloom-asset::png` | — |
| S11 | 不覆盖/不修复 | blob 只 `hard_link` 创建；已存在不一致 → `HASH_MISMATCH`；不自动修复、不重写（`EX-F5-08`） | `store.rs` | — |
| S12 | 静态门禁 | `check_no_mut_world.sh`（新增 `asset.rs`/`vibeloom-asset/src`/两 CLI 文件；6 条 `&self` 否定 grep；`bundle_verify`/`bundle_replay` 体内 `self.world` 计数 == 0；asset 目录禁 `&mut World`/`persist`/`record_event`/`recompute_hash`/`apply_command`/`mem::replace`）；`check_p2_determinism.sh`（asset 专项：禁浮点/禁壁钟/禁随机/禁 HashMap/依赖白名单/`world` 反向依赖/`eval` 不得依赖 asset）；`check_projection_whitelist.sh`（域串 26B/18B、`ManifestPreimage` 6 字段、`BundlePreimage` 8 字段、`Asset` 不出现在 `logical_state_projection`） | `scripts/*` | `GATE_FAIL` |
| S13 | `verify`/`replay` 的零写可测性 | CLI 层不构造世界（`A-75-17`）；`impl` 体内零 `self.`；目录/文件前后 diff（`TC-F5-C-25/29`） | §5.6 | — |

> F5 **无登录、无账号、无权限系统、无密钥、无凭据、无网络、无服务端**；攻击面 = 本地文件读 + 本地文件写 + 哈希完整性（与 `docs/73 §10` 一致）。

---

## 十一、与 `docs/72`/`docs/73`/`docs/74` 的一致性检查表

| 检查项 | docs/72 | docs/73 | docs/74 | 本文（75） | 结论 |
|---|---|---|---|---|---|
| 新 crate / 模块 | §8.1「新增 `vibeloom-asset`」 | §4.1 文件清单 14 文件 | §2.1 结构清单 | §2.3 引用的 DTO 属 `vibeloom-asset::report` | ✅ 一致 |
| `AssetApi`（4 方法，1 个 `&mut`） | §2.1 写入边界 | §8.1 trait 定义 | §2.3 只读/写入矩阵 | §2.1 逐方法签名 | ✅ 一致 |
| `BundleApi`（3 方法，全 `&self`） | §4.2 | §8.1 | §2.3 | §2.1 + §5.6 自由函数形态 | ✅ 一致（`A-75-17` 细化可实现形式） |
| 成功码 | §4 注（建议字面量） | `A-F5-05` 定盘 | §3.3 词表 | §1 + §5.1 | ✅ 一致（`ASSET_OK`/`BUNDLE_OK`/`REPLAY_MATCH`） |
| `asset import` `data` 11 字段 | §4.1 | §8.3 表 11 行 | §8.4 成功码段 11 字段 | §5.2/§5.3 与键序 | ✅ 一致（顺序同） |
| `asset list` 6 键元素、`format_digest` 省略 | §4.1（标 `?`） | `A-F5-13` | §5.5 尾注 | §3.3「恒省略」 | ✅ 一致 |
| `asset export` 6 字段 | §4.1 | §8.3 | §8.4 | §3.4 | ✅ 一致 |
| `asset manifest` 8 字段含 `manifest` | §4.1（正文提 `data.manifest`） | §8.3（`manifest` 字段 + 判据） | §6.4 末条（`data.manifest` 与文件逐字节） | §3.5 + `A-75-13` | ✅ 一致（本文补判据的比对方式） |
| `bundle export` 10 字段 | §4.2 | §8.3 | §7.8 | §4.2 | ✅ 一致 |
| `bundle verify` `checks` 6 键 | §4.2（键序） | §7.8（表按求值序 + 输出键序） | §8.3（输出键序） | §4.3 + `A-75-02`（明示两序不同） | ✅ 一致（本文消歧） |
| `bundle replay` 7 字段含 `expected?` | §4.2 | §7.8 | — | §4.4 | ✅ 一致 |
| `matched` 判据 | §4.2「表示与 expect 及 snapshot.logical_hash 一致」 | §7.8 | — | §4.4 公式冻结 | ✅ 一致（本文写成公式） |
| `--expect` 格式 | §4.2（`0x`+64 小写、非法 → `ERR_PARAM_TYPE`） | §8.2 参数表（`docs/73:782`） | `FZ-74-07` 同口径 | §4.4 | ✅ 一致 |
| 退出码 | §5.1 表 | §1.2 `A-F5-22` | §8.4 表 | §6.1 表 + §6.2 补 4 行 | ✅ 一致（本文补「0 字节/`--expect`/pending 不带 data/结构层无 locator」） |
| 护栏阈值 | §3.3 | §9.2 | §9.1 | §6.3 | ✅ 一致（同值同源） |
| 路径守卫复用 | §4.1/§4.2 | `A-F5-06` | §8.1 | §10 S1/S2 | ✅ 一致（本文补语义逐条与边界说明） |
| 四关顺序 | §4.2 | §7.9 | §7.8 | §4.2 表 | ✅ 一致（G1→G2→G3→G4） |
| 校验层次 / locator | §4.2（定位项） | §7.8 | §8.1~§8.3 | §4.3 表 + §6.2 | ✅ 一致 |
| `verify` 场景步骤 | §8.1 | §8.5 | §11.2 | §8.4（V-F5-01..12） | ✅ 一致 |
| `gen_gh_f5.py` 边界 | §8.1 | `A-F5-14` | §11.2 | §8.5 | ✅ 一致 |
| 计数口径 30/20 | §8.2 C-6（待统一） | `A-F5-07` 定盘 | §10.1 | §1 + §9 | ✅ 一致（本文按 `A-F5-07`） |
| Web 改动面 | §7.1 AC-F5-10 | §11.1 | §10.5 | §8.2 `TC-F5-C-34` | ✅ 一致 |
| 已知限制 | — | §6.5/§12 | `KL-F5-01..05` | §4.4 `A-75-16`、§10 S2 | ✅ 一致 |

### 11.1 本文相对上游的**差异/细化**清单（均为「细化或消歧」，不改语义）

| 编号 | 内容 | 上游依据 | 性质 |
|---|---|---|---|
| D-75-01 | 引入两个自由函数 `verify_bundle_bytes` / `replay_bundle_bytes`，让 `verify`/`replay` 在 CLI 层无需构造 `Contract` | 落地 `docs/73 A-F5-12`（不打开 `--world`） | 细化（接口可实现形式） |
| D-75-02 | `checks` 输出键序（`docs/72` 顺序）与求值/定位优先序（`docs/73` 顺序）显式区分 | `docs/72 §4.2` × `docs/73 §7.8` | 消歧 |
| D-75-03 | 失败带 `data` 的**穷举清单**（3 类）与 `EX-F5-09`「pending 阻断不带宽定位」 | `docs/72 §六` + `docs/73 A-F5-22` | 细化（原仅说"定位输出"） |
| D-75-04 | `--kind` 严格小写、扩展名大小写不敏感 | `docs/72 INV-F5-06`（未言大小写） | 冻结（`A-75-10`） |
| D-75-05 | `asset export` 不加末尾 LF；`manifest`/`bundle` 加一个 LF | `docs/72 AC-F5-07` vs `docs/74 §6.3` | 消歧（`A-75-12`） |
| D-75-06 | 0 字节输入归 `ERR_SCHEMA_INVALID` | 上游未列 | 补充（`A-75-19`） |
| D-75-07 | blob 级摘要失败在 `asset export`/`asset manifest` 也带 `{failed:"blob:<0x…>"}` | `docs/72 EX-F5-08`「<定位项>」 | 细化（`A-75-03`） |
| D-75-08 | 重复键/CRLF/BOM/多 LF 的归因（L1-6 而非新检测器） | `docs/74 FZ-74-03` 同族 | 细化（`A-75-08`） |

### 11.2 未决 / 假设清单（**不阻塞施工**）

| 编号 | 假设 / 未决 | 当前处理 | 若被推翻的影响 |
|---|---|---|---|
| **Q-75-01** | `asset export`/`asset manifest` 的 `HASH_MISMATCH` 是否希望统一成 `{verified:false, failed:…}` 形状 | 取 `{failed:"blob:<0x…>"}`（`@A-75-03`，最小必要） | 改形状需同步 `cli` 与 `docs/76` 用例（局部） |
| **Q-75-02** | `--pretty` 下 `data` 的 `manifest` 是否仍要求与文件"逐字节相等" | 否：判据为紧凑重序列化；`--pretty` 只排版 | 若要求"stdout 文本 == 文件"，须在 `--pretty` 下禁用或改判据（影响 UX，不建议） |
| **Q-75-03** | `asset_import` 是否应提供 `--dry-run`（只校验不落盘） | 不做（`docs/72 §4.1` 无该参数；`X-F5` 范围诚实） | 若需要，作为 0.5.x 增量另登记 |
| **Q-75-04** | `bundle verify --bundle -`（stdin） | 不做（仅文件路径；`-` 视作普通文件名 → 不存在 → `RESTORE_FAIL`） | 若需要，须新增输入通道约定（影响面 = 单参数） |
| **Q-75-05** | `asset list` 是否需要 `--kind` / `--id` 过滤 | 不做（4 条命令的参数面已冻结；`--id` 过滤可由 `asset export` 语义覆盖） | 追加可选参数属增量、不破坏旧契约 |
| **Q-75-06** | `bundle replay` 的 `isolated:true` 字段是否多余 | 保留（承 `docs/72 §4.2` 的 data 清单） | 删除为破坏性变更 |

---

## 十二、验证命令（**已实际验证**：执行记录见 `docs/76`）

```bash
# 构建与全量测试
cargo build --release --locked
cargo test --workspace --locked

# 黄金值（独立参考实现，禁预填）
python3 scripts/gen_gh_f5.py --check tests/data/f5_sample.manifest.json tests/data/f5_sample.bundle.json

# 端到端主路径（示意：--world 为临时目录）
./target/release/vloom init --world /tmp/vl-f5 --schema-version 4
./target/release/vloom asset import --world /tmp/vl-f5 --file tests/data/f5_sample.gltf
./target/release/vloom asset import --world /tmp/vl-f5 --file tests/data/f5_sample.obj
./target/release/vloom asset import --world /tmp/vl-f5 --file tests/data/f5_sample.png
./target/release/vloom step --world /tmp/vl-f5 --ticks 1
./target/release/vloom asset list --world /tmp/vl-f5
./target/release/vloom asset manifest --world /tmp/vl-f5 --out /tmp/f5.manifest.json
./target/release/vloom asset export --world /tmp/vl-f5 --id n1 --out /tmp/f5.export.gltf
sha256sum /tmp/f5.export.gltf tests/data/f5_sample.gltf      # 两行摘要相同（AC-F5-07）
./target/release/vloom bundle export --world /tmp/vl-f5 --out /tmp/f5.bundle.json
./target/release/vloom bundle verify --bundle /tmp/f5.bundle.json
./target/release/vloom bundle replay --bundle /tmp/f5.bundle.json                      # matched=true
./target/release/vloom bundle replay --bundle /tmp/f5.bundle.json --expect "$(./target/release/vloom hash --world /tmp/vl-f5 | python3 -c 'import json,sys;print(json.load(sys.stdin)["data"]["hash"])')"

# 只读断言（5 条只读命令前后不变）
before=$(sha256sum /tmp/vl-f5/.vibeloom/world.bin /tmp/vl-f5/.vibeloom/events.log /tmp/f5.bundle.json)
./target/release/vloom asset list --world /tmp/vl-f5
./target/release/vloom asset manifest --world /tmp/vl-f5 --out /tmp/f5.m2.json
./target/release/vloom asset export --world /tmp/vl-f5 --id n1 --out /tmp/f5.e2.gltf
./target/release/vloom bundle verify --bundle /tmp/f5.bundle.json
./target/release/vloom bundle replay --bundle /tmp/f5.bundle.json
after=$(sha256sum /tmp/vl-f5/.vibeloom/world.bin /tmp/vl-f5/.vibeloom/events.log /tmp/f5.bundle.json)
[ "$before" = "$after" ] && echo READONLY_OK

# 负例（路径守卫 / 版本 / 篡改）
./target/release/vloom asset manifest --world /tmp/vl-f5 --out /tmp/vl-f5/.vibeloom/m.json   # ERR_PARAM_TYPE / exit 2
./target/release/vloom init --world /tmp/vl-f5-x --schema-version 5                          # ERR_SCHEMA_INVALID / exit 2 且目录未创建
./target/release/vloom verify --scenario f5-asset-bundle
./target/release/vloom verify --scenario save-step-restore
./target/release/vloom verify --scenario p2-cross-domain
./target/release/vloom verify --scenario p3-timeline-video
./target/release/vloom verify --scenario f4-readonly-preview

# 门禁
bash scripts/check_no_mut_world.sh
bash scripts/check_p2_determinism.sh
bash scripts/check_projection_whitelist.sh
bash scripts/release_smoke.sh ./target/release/vloom
bash tests/qa/01_core_determinism.sh
bash tests/qa/04_p2_crossdomain.sh
bash tests/qa/05_p3_timeline_video.sh
bash tests/qa/06_f4_readonly_preview.sh
bash tests/qa/08_f5_asset_bundle.sh
node --test web/tests/sampler.test.mjs
```

---

## 十三、检查清单

- [x] `AssetApi`（4 方法）/`BundleApi`（3 方法）逐签名与语义、`&self` 只读保证、唯一 `&mut` 入口、与 `CommandApi`/`QueryApi`/`ValidationApi`/`SnapshotApi`/`FrameApi`/`ObserveApi` 关系、根目录访问器（不破坏旧 API）→ §二
- [x] 写盘归属裁决（contract 产字节 / CLI `--out` 落盘 / blob 例外）→ §1 `A-75-01`、§二.3、§三/§四
- [x] `vloom asset` 4 子命令全参数、默认值、约束、检查次序、`data` 键序、成功码、失败路径、退出码、stdout/stderr 分工、去重行为、`asset_id` 预测、路径守卫与原子写 → §三
- [x] `vloom bundle` 3 子命令全参数、`data` 键序、`--expect` 校验、`matched` 判据、`verify`/`replay` 对 `--world` 零读写（含自由函数形态）→ §四、§5.6
- [x] JSON 输出契约：成功体逐命令表 + 示例（占位哈希、标注非黄金值）、manifest/bundle 文件示例、失败体 5 种形状与「哪些带 data」穷举 → §五
- [x] 参数/边界/错误映射总表（EX-F5-01..14 + 4 个补充行 + 26 条边界）、JSON 解析严格性 15 条归因 → §六
- [x] 只读与确定性断言清单（R1~R8 + D1~D10）→ §七
- [x] 契约测试矩阵（库层 `TC-F5-L-01..14` + CLI 层 `TC-F5-C-01..34`）、AC-F5-01..27 映射、`f5-asset-bundle` 场景 V-F5-01..12、`gen_gh_f5.py` 职责与输出格式（无 hex）→ §八
- [x] 与既有 23 条叶命令零语义漂移（30 叶/20 组、旧参数不变、`init` 默认与边界 4→5、旧黄金值/verify/门禁回归）→ §九
- [x] 安全契约（守卫语义逐条与边界、只读输入、blob 拒符号链接、体量/递归、base64 严格、错误不回显绝对路径、无网络、门禁项）→ §十
- [x] 与 `docs/72`/`docs/73`/`docs/74` 一致性检查表 + 8 条差异/细化 + 6 条未决/假设 → §十一
- [x] 验证命令（**未实际验证**）→ §十二；不含业务代码；全部哈希为占位符并标注非黄金值；**禁预填 `GH-F5-*`**

---

_产出：架构师 高见远 · 基线 v0.4.0 · 面向 `0.5.0`（F5）· 仅接口契约与 CLI 规范，不含业务代码 · 汇报对象：交付总监 齐活林。_
