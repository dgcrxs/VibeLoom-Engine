# VibeLoom / 织界 · F6 接口契约与 CLI（场景图只读契约面 · `scene` 命令组 · JSON 契约与测试矩阵）

> 文档编号：84 ｜ 版本：v0.6.0-F6 ｜ 阶段：Phase 5 接口契约与 CLI 定盘 ｜ 产出角色：架构师 高见远
> 依据 Skill：`architecture.api_standard`、`architecture.security_architecture`、`api.api_design_orchestrator`、`api.endpoint_contract_design`；风格沿用 `docs/75`（F5 接口契约与 CLI）
> 执行模式：**严格模式（strict）**（命中：新只读契约面 / 新命令组 / 独立哈希域 / 路径守卫与原子写 / 失败零副作用）
> 上游输入：`docs/81`（FR-F6-01..16、INV-F6-01..16、§3.1 6 节点语义、§3.2 `SceneGraphDescription` 规格、§3.3 护栏、§四 CLI、§5.1 错误码、EX-F6-01..14、AC-F6-01..30、§8.1 `GH-F6-00~05`、§8.2 C-9..C-16）、`docs/82`（§1.2 A-F6-01..16、§7 DTO/canonical/预映像、§8 `SceneApi`/CLI、§9 护栏、§11 门禁、§12 安全）、`docs/83`（FZ-83-01..08、§6.2/§6.3 逐字段、§7 L1~L5 校验矩阵、§8 护栏与边界值、§9 兼容、§10 `FV-F6-01..16`、§11 两份 JSON Schema）；实际代码基线：`cli/vloom/src/{output.rs,main.rs,commands/{frame,preview,asset,mod}.rs}`、`engine/vibeloom-contract/src/{lib,observe,asset}.rs`
> 权威声明：本文是 **F6 切片接口契约面、CLI 命令契约、输入输出 JSON 契约、错误映射、只读/确定性断言、契约测试矩阵与 Web 加载契约** 的唯一裁决依据；与 `docs/81`/`docs/82`/`docs/83` 完全一致，凡上游以「建议/可由架构定稿/未写死」出现的接口细节，一律在本文定盘（§1.2 裁决清单 `A-84-xx`）；对上游细小笔误按 `docs/81` 需求 + `docs/82` 架构 + `docs/83` 结构表与 JSON Schema 显式裁决（§1.3）。
> 沿用铁律：`{ok,code,data,error}` 与退出码 0/1/2/3/4/5/6 零改；成功码 `SCENE_OK`（**非 `VlimoError` 枚举成员**）；零新增 `VlimoError`/`CommandKind`/`EventType`/`EvalMode`；`SceneApi` 全 `&self`、只产 DTO/字节不写盘、`--out` 落盘归 CLI、复用 `frame::guard_out_path` + `frame::write_export_file`；场景图描述与派生全整数/定点、零 `null`、禁浮点 token、末尾恰一个 LF 且不受 `--pretty` 影响；F4 `SceneDescription`/`VIBELOOM_SCENE_V1`/`scene_hash`/`GH-F4-00~02`/`scene schema_version=1` 零改；**黄金值禁预填**（示例哈希一律占位并标注「示意，非黄金值」）。
> **本文不含业务代码**：全部为签名、字段、键序、协议、常量、判据与测试矩阵；示例 JSON 仅用于结构说明，含占位哈希。

---

## 一、结论与裁决清单

### 1.1 结论

- **F6 接口层增量只有三件事，全部「只追加」**：① 契约面 `engine/vibeloom-contract/src/scene.rs` 新增只读 trait **`SceneApi`（3 方法，全 `&self`）**，只产 DTO/字节，不写盘（`A-84-01`）；② CLI 新增顶层 `scene` 组 **2 叶命令**（`describe [--out <file>]` / `mesh [--node <id>]`，叶子 30→**32**、顶层组 20→**21**），成功码 `SCENE_OK`，沿用 `output.rs` 的 `{ok,code,data,error}` 与 `frame.rs` 的路径守卫 + 原子写（`A-84-02`）；③ 输入/输出 JSON 契约（`SceneGraphDescription` 14 顶层 + **55 嵌套子字段槽**、canonical 单行 + 末尾恰一个 LF、零 `null`、`fail_error`/`fail_data` 失败形状）与 Web 顶层判别键分派契约（`A-84-03`）。
- **一条铁律贯穿全文**：**`SceneApi` 与 `scene` 只读命令零写 `--world`、零消费预算、零追加事件、零 `&mut World`；`--out` 是唯一允许的外部写面且必须先过 `guard_out_path` 再原子写；`--pretty` 只影响 stdout 排版，绝不改变任何写盘字节或 `data.scene_graph` 字节。** 同参两次调用、`--out` 文件与 `data.scene_graph` 三者逐字节相等。
- **是否阻塞下一步**：否。方法签名、`data` 键序、成功码、失败形状、错误→退出码→是否带 `data`、JSON 严格性、只读/确定性断言、56 条契约测试矩阵（库层 20 + CLI 层 30 + Web 层 6）与 AC-F6-01..30 映射一次写死，后端/前端/QA 可照图施工。
- **最大风险**：① `SceneApi` 或 CLI 只读路径顺手 `persist`/`record_event`/`budget.check` → 破坏只读承诺（R1~R8 + `check_no_mut_world.sh`）；② `--out` 越过路径守卫或非原子写 → 半截文件、破坏失败零副作用；③ `--pretty` 误改 `data.scene_graph`/`--out` 字节或追加第二个 LF → `GH-F6-05` 分叉；④ 失败带 `data` 的形状与 `fail_error` 混用 → QA 断言假红（§4.2 唯一归因）；⑤ Web 加载 F6 描述误走 F4 路径或 `innerHTML` 注入 → XSS/白屏（§八）。

### 1.2 本文裁决清单（接口层定稿，`docs/81/82/83` 未写死处）

| 裁决 ID | 裁决点 | 定盘结论 | 依据 / 理由 |
|---|---|---|---|
| **A-84-01** | `SceneApi` 方法集与边界 | 3 方法全 `&self`：`project_scene_graph` / `scene_graph_json` / `scene_meshes`；只产 DTO/字节，零写盘；`--out` 落盘归 CLI（§2） | `docs/82 §8.1`、`docs/83 §2.1` 已定 3 方法；沿用 `AssetApi`/`BundleApi`「契约只产字节」先例 |
| **A-84-02** | `scene` 组命令与成功码 | `describe [--out <file>]` / `mesh [--node <id>]`；成功码 `SCENE_OK`（非枚举成员）；`describe` 的 `data` = `DescribeData`(8 键)、`mesh` 的 `data` = `MeshData`(4 键) | `docs/81 §四`、`docs/82 §8.3` |
| **A-84-03** | 输出通道与返回体形状 | stdout 恒 JSON（`--json` 默认；`--pretty` 仅排版 stdout）；成功 `error:null`；失败 `fail_error` → `data:null`，`fail_data` → `data:{…}`；stderr 仅失败时 `eprintln!("{code}")` | 真实代码 `output.rs::succeed/fail_with/fail_error/fail_data`，零改 `output.rs` |
| **A-84-04** | 失败带 `data` 的唯一集合 | **仅 `HASH_MISMATCH`（摘要/篡改定位）与 `verify` 场景断言失败带 `data`**，其余全部 `data:null`；`HASH_MISMATCH` 的 `data` 恒 `{"failed":"<locator>"}`，locator ∈ `{scene_graph_hash,source_hash,derived_hash,blob:<0x…>}`、绝不含绝对路径 | 贴合 `docs/75 §5.4` 极简先例与 `docs/83 §7.1`「定位输出」；单一判据源，禁各命令自造 `data` 形状 |
| **A-84-05** | `SceneMeshReport` 与 `MeshData` 的关系 | 库层 `SceneMeshReport` 字段序 = `MeshData` 4 键（`mesh_count, meshes, source_hash, scene_graph_hash`），`meshes[]` 为 **5 键摘要项**（`node_id, source_kind, vertex_count, face_count, derived_hash`，按 `node_id` 升序）；完整 `vertices`/`faces` 由 `project_scene_graph().derived_meshes` 提供，不在 `scene mesh` 重复 | `docs/82 §8.1`/`§8.3`、`docs/83 §2.1`；摘要与完整分离，避免超大报告 |
| **A-84-06** | JSON 严格性判据归属（CLI 侧 vs Web 侧） | F6 CLI **无外部场景图 JSON 输入参数**（Q-F6-07 不做 `scene validate`）；`docs/83 §7.2` 的 L1~L5 在 **CLI/库侧** 表现为「投影产出字节的规范化自检 + `source_hash=world.hash()` + `scene_graph_hash` 重算一致」，在 **Web 侧** 表现为「加载外部 F6 描述的 14 键闭合/禁浮点/规范化/`scene_graph_hash` 本地重算」（Web 不接触 World，不做 `source_hash==world.hash()`） | `docs/81 Q-F6-07`、`docs/83 §7.2 L1-7`；消歧 L1 的适用主体，防止实现误加输入参数 |
| **A-84-07** | `--out` 回显与信息泄漏边界 | 成功 `data.out` 与失败路径回显**仅回显用户传入的原始路径字符串**（不 `canonicalize` 为绝对路径）；`error` 文本一行业务描述，不含绝对路径/环境变量/主机名 | `docs/82 §12`、`output.rs` |
| **A-84-08** | 命令检查次序（防先写后错） | ① clap 解析 → ② `describe` 若有 `--out` 先 `guard_out_path`（先于求值/写盘）→ ③ `commands::open(root, seed, budget)` 只读打开 → ④ `SceneApi` 投影 → ⑤ `describe` 若有 `--out` 用 `write_export_file` 原子写 + 读回 → ⑥ `succeed("SCENE_OK", data, pretty)` | `docs/82 §8.2`；守卫前置保证失败零副作用 |
| **A-84-09** | `mesh --node` 的可派生类型集与过滤语义 | 可派生类型 = `Box`/`Mesh`/`Extrude`；无 `--node` 投影全部可派生项，有 `--node` 仅投影该项（1 项或 0 项，不因无派生项报错）；节点不存在 → `ERR_NODE_NOT_FOUND`，存在但非可派生类型 → `ERR_PARAM_TYPE` | `docs/81 §四`、`docs/82 §8.1`/`§8.2` |
| **A-84-10** | `--pretty` / `--json` 语义 | `--json` 恒默认（无 `--json` 也输出 JSON）；`--pretty` 只改 stdout 的 `serde_json::to_string_pretty`，**不改变** `--out` 文件字节、`data.scene_graph` 对象内容、`scene_graph_hash` 与任何写盘字节 | `docs/75 §5.1`、`docs/83 §6.1` |

### 1.3 与 `docs/81`/`82`/`83` 的差异与显式裁决

| # | 位置 | 上游表述 | 裁决（本文权威口径） | 依据 |
|---|---|---|---|---|
| **D-84-01** | `docs/82 §7.3`、`docs/83 §6.3` 标题 | `mesh_refs[]` 元素「**10 键**」；`docs/83 §6.3` 汇总「嵌套 56 子字段槽 / 70 字段槽」 | **裁决为 9 键**：`node_id, src, kind, sha256, byte_len, av, sx, sy, sz`（两份字段表与 `docs/83 §11.1 meshRefItem` 的 `required` 均为 9 项）；嵌套子字段槽相应为 **55**（3+3+3+11+10+5+9+9+2），顶层 14 + 55 = **69 字段槽**。此为标题计数笔误，不影响任何字段定义、JSON Schema、canonical 字节或哈希 | 以字段表与机器可校验 JSON Schema 为准（`docs/83 §11.1`）；`docs/81 §3.2` 未规定子字段计数 |
| **D-84-02** | `docs/82 §7.3` `derived_meshes[].params` 文本列举 | `extrude_rect` 写作 `{"bevel","depth","contour_kind":0}`（文本序） | 采用 `docs/83 FZ-83-01` 的 **UTF-8 字节序** `{"bevel","contour_kind","depth"}`（`contour_kind=0` 或 `2`）；四组 params 一律 UTF-8 字节序 | `docs/82 §5.2` 与 `docs/83 FZ-83-01` 已明确嵌套对象键序 = UTF-8 字节序 |
| **D-84-03** | `docs/82 §5.4`、`docs/81 §3.1` vs 主理人定盘第 4 点示例 | `Mesh.src=0 AssetRef / src=1 box`（`docs/82 A-F6-02` 已显式裁决） | 沿用 `docs/82 A-F6-02`：`src=0` AssetRef、`src=1` box，`docs/83 §3.2/§4.2` 一致 | `docs/81 §3.1` 为唯一需求裁决依据 |
| **D-84-04** | `docs/83 §7.2 L1-7` | `source_hash == world.hash()` + `scene_graph_hash` 重算比对 | 拆分为 CLI 侧（二者均验）与 Web 侧（仅 `scene_graph_hash` 重算，Web 不接触 World 故不验 `source_hash==world.hash()`），见 `A-84-06` | 消歧适用主体，不改校验强度 |

> 除以上 4 条（1 条计数笔误、1 条键序细化、1 条沿用已裁决、1 条主体消歧）外，本文与 `docs/81`/`82`/`83` **逐字段、逐键序、逐码、逐阈值完全一致**；不新增任何错误码、判别式、投影字段或哈希域。

### 1.4 主理人 10 项要求对照

| 要求 | 落实位置 |
|---|---|
| 1. `SceneApi` 3 方法签名/语义/receipt/只读/关系 | §二 |
| 2. `vloom scene` 2 子命令完整契约 | §三 |
| 3. 输入输出 JSON 契约（示例/失败形状/解析严格性） | §四 |
| 4. 参数/边界/错误映射总表 + FZ-83-01..08 逐条落条款 | §五、§4.6 |
| 5. 只读/确定性断言清单 | §六 |
| 6. 契约测试矩阵 + AC-F6-01..30 映射 + verify/gen_gh_f6.py/注入门禁 | §七 |
| 7. Web 壳加载契约 | §八 |
| 8. 与既有 30 叶命令零漂移兼容性 + C-9..C-16 | §九 |
| 9. 安全契约 | §十 |
| 10. 与 docs/81/82/83 一致性检查表 + 未决/假设清单 | §十一 |

---

## 二、契约面 `SceneApi`（`engine/vibeloom-contract/src/scene.rs`）

### 2.1 逐方法签名与语义

```rust
//! F6 场景图只读契约面（全 &self；不 persist / record_event / recompute_hash /
//! budget.check / eval_edit / tick_once / 读壁钟；只看已应用节点，忽略 pending_commands）。
//! 本模块只产 DTO/字节，不写盘；`--out` 落盘在 CLI 层（A-84-01）。

pub trait SceneApi {
    /// [M1] 只读投影 F6 场景图描述（CLI `scene describe` 的数据源）。
    /// 依次执行：解析 6 类已应用描述符节点 → 绑定校验（§2.3 引用 binding）→
    /// AssetRef 只读校验（read_blob）→ Box→Mesh/Mesh/Extrude 纯函数派生 →
    /// 构 14 键 SceneGraphDescription → scene_graph_hash 重算 → 8 MiB 体积预检。
    /// 返回完整 DTO（含 derived_meshes 的 vertices/faces 与 derived_hash）。
    fn project_scene_graph(&self) -> Result<SceneGraphDescription, VlimoError>;

    /// [M2] 只读导出场景图描述 canonical JSON 文本（CLI `scene describe` 的写盘/stdout 字节源）。
    /// = canonical_json(project_scene_graph()) + 恰一个 '\n'（紧凑单行，不含第二个 LF，
    /// 不受 --pretty 影响）；序列化后 > MAX_SCENE_GRAPH_JSON_BYTES(8 MiB) → BUDGET_EXCEEDED。
    /// 只产 String，不写盘。
    fn scene_graph_json(&self) -> Result<String, VlimoError>;

    /// [M3] 只读导出节点网格描述符（CLI `scene mesh` 的数据源）。
    /// None → 全部可派生项（Box / Mesh(src=1) / Mesh(src=0) 描述符项 / Extrude，按 (node_id,derive_tag) 升序）；
    /// Some(id) → 仅该项；节点不存在 → ERR_NODE_NOT_FOUND；
    /// 存在但非 Box/Mesh/Extrude → ERR_PARAM_TYPE；派生溢出/退化 → EVAL_ERROR。
    /// 返回 SceneMeshReport（4 键摘要，A-84-05），只产 DTO，不写盘。
    fn scene_meshes(&self, node: Option<&NodeId>) -> Result<SceneMeshReport, VlimoError>;
}
```

| 方法 | 入参 | 成功返回 | 只读保证 | 允许失败码（详见 §5.2） |
|---|---|---|---|---|
| `M1 project_scene_graph` | 无 | `SceneGraphDescription`（14 顶层键，`docs/83 §6.2`） | 全 `&self` / `&World`；零 `&mut World`、零写盘、零预算、零事件、零壁钟 | `ERR_PARAM_TYPE` / `ERR_CYCLE_DETECTED` / `ERR_NODE_NOT_FOUND` / `RESTORE_FAIL` / `HASH_MISMATCH` / `ERR_SCHEMA_INVALID` / `EVAL_ERROR` / `BUDGET_EXCEEDED` |
| `M2 scene_graph_json` | 无 | `String`（canonical JSON + 末尾恰一个 `0x0A`） | 同 M1；**不写盘**（`--out` 由 CLI 执行） | 同 M1 |
| `M3 scene_meshes` | `node: Option<&NodeId>` | `SceneMeshReport`（4 键，`A-84-05`） | 同 M1；零写盘 | `ERR_NODE_NOT_FOUND` / `ERR_PARAM_TYPE` / `ERR_CYCLE_DETECTED` / `RESTORE_FAIL` / `HASH_MISMATCH` / `EVAL_ERROR` / `BUDGET_EXCEEDED` |

**实现委托约定**（与 `docs/82 §8.1`、`docs/83 §2.2` 一致）：`impl SceneApi for Contract` 的每个方法单行委托 `vibeloom_scene::{project_scene_graph, scene_graph_json, scene_meshes}(&self.world, &AssetStore::from_store(&self.store), ...)`，`impl` 体内**零 `self.` 写操作**；`AssetStore::from_store(&self.store)` 现场构造、**不缓存**；`Contract` 5 字段（`world/events/store/budget/no_persist`）**零变化**。

### 2.2 返回 DTO 逐字段与键序

| DTO | 位置 | 字段序（= JSON 键序） |
|---|---|---|
| `SceneGraphDescription` | `vibeloom-scene::scene_graph` | 顶层 14 键：`format_version, scene_graph_schema_version, world_schema_version, source_hash, scene_graph_hash, units, nodes, shape2d, transform, material, uv, mesh_refs, derived_meshes, render_hints`（`render_hints` 可选，`FZ-83-04`）；嵌套 55 子字段槽见 `docs/83 §6.3` 与本文 §4.3 |
| `SceneMeshReport`（= `MeshData`） | `vibeloom-scene::report` | 4 键：`mesh_count, meshes, source_hash, scene_graph_hash`；`meshes[]` 元素 5 键：`node_id, source_kind, vertex_count, face_count, derived_hash`（`A-84-05`） |
| `DescribeData`（CLI 包装，8 键） | `vibeloom-scene::report` | `scene_graph_hash, source_hash, world_schema_version, scene_graph_schema_version, node_count, derived_mesh_count, out?, scene_graph`（`docs/82 §8.3`；`out` 仅给 `--out` 时出现） |

> `DescribeData.scene_graph` 为**完整 `SceneGraphDescription` 对象**；判据 `canonical_json(data.scene_graph) + "\n"` == `--out` 文件字节（逐字节，见 §3.4、§6.2 D3）。

### 2.3 `&self` 只读保证与禁止项

| 禁止项 | 判据 / 门禁 |
|---|---|
| 任何 `&mut World` / `&mut self.world` / `mem::replace` | `check_no_mut_world.sh` 目录扫描（`vibeloom-scene/src`、`contract/src/scene.rs`、`commands/scene.rs`） |
| `persist` / `record_event` / `recompute_hash` / `apply_command` / `budget.check` | 同上 + 7 项基线向量（§六） |
| 读壁钟 / 随机数 / 共享可变状态 / 无序容器 | `check_p2_determinism.sh`（`NON_DETERMINISTIC_CLOCK_READ`） |
| `float_view` 被 `hash.rs`/`canonical.rs`/`derive.rs`/`scene_graph.rs` 引用 | `check_p2_determinism.sh` 反向依赖检查 |
| 布局字段 / `render_hints` / `render_settings` / 时间戳 / 绝对路径进 `SceneGraphPreimage` | `check_projection_whitelist.sh`（12 字段 + 排除词） |
| 任何写盘调用（`std::fs::write`/`File::create`） | `contract/src/scene.rs` 零文件 IO；仅 CLI `commands/scene.rs` 调 `frame::write_export_file` |

### 2.4 与既有 trait 的关系（不许越界，`docs/82 §8.1`）

| 面 | 关系 | 边界 |
|---|---|---|
| `ObserveApi`（F4） | **并列只读、互不调用**；`observe.rs` 零改动 | `SceneApi` 不碰 `render_items`/`scene_hash`/`VIBELOOM_SCENE_V1`；`ObserveApi` 不感知 6 类新节点 |
| `AssetApi` / `BundleApi`（F5） | **复用 `AssetStore::read_blob`** 只读校验 `AssetRef`；`asset.rs` 零改动 | `SceneApi` 不写 `assets/`、不调 `asset_import`；`Asset` 节点仍不进 F4 `render_items` |
| `CommandApi` | **无调用**（`SceneApi` 只读） | 状态变更只经既有 `CommandApi::submit` 命令流 |
| `QueryApi` / `ValidationApi` | **无调用**；`query --kind` 不扩取值；`validate` 规则集零新增 | `scene describe`/`mesh` **不触发 `validate`**（沿用「只读投影不得 validate」禁令） |
| `SnapshotApi` / `FrameApi` | **无关系** | 不调 `frame_at`/`export_sequence`/`encode_snapshot` |
| 事件 / 判别式 | **零新增** | 只读命令不 `record_event`；`EventType`/`CommandKind`/`EvalMode` 零新增 |

---

## 三、`vloom scene` 完整 CLI 契约

### 3.1 命令树与全局参数（32 叶 / 21 顶层组，`docs/82 §8.2`）

```text
vloom [全局：--world <DIR> | --json | --pretty | --seed <U64> | --budget <N>]
├── … 既有 20 顶层组 / 30 叶命令（零语义漂移，§九）
└── scene ──┐ 【新顶层组，2 叶】
            ├── describe [--out <file>]     只读导出确定性场景图描述 JSON
            └── mesh [--node <id>]          纯函数 Box→Mesh / 节点网格投影（零写盘）
```

- 全局参数沿用 `cli/vloom/src/main.rs` 既有定义，**零新增、零改语义**；`--world` 缺省按既有隐式世界口径（未 init → 空世界，`scene describe` 返回合法空场景图，`SCENE_OK`/exit 0，EX-F6-14）。
- `--json` 恒默认；`--pretty` 仅排版 stdout（`A-84-10`）。

### 3.2 `scene describe [--out <file>]`

| 项 | 契约 |
|---|---|
| 参数 | `--out <file>`（可选，字符串路径）。默认值：无（仅 stdout）。约束：非空；不得落在 `<world>/.vibeloom/` 之内（`guard_out_path`）；输出体积 ≤ `8_388_608` B |
| 成功码 | `SCENE_OK`（非枚举成员），exit 0 |
| `data` 键序（`DescribeData`，8 键） | `1 scene_graph_hash, 2 source_hash, 3 world_schema_version, 4 scene_graph_schema_version, 5 node_count, 6 derived_mesh_count, 7 out?（skip_serializing_if None）, 8 scene_graph` |
| 关键断言 | `data.scene_graph` 为完整 14 键对象；`canonical_json(data.scene_graph) + "\n"` 与 `--out` 文件**逐字节相等**；`node_count == scene_graph.nodes.len()`；`derived_mesh_count == scene_graph.derived_meshes.len()`；`source_hash == world.hash()`；同参两次调用逐字节相同；空世界时 7 个数组均 `[]` |
| 失败路径 | `--out` 空或落 `.vibeloom/` → `ERR_PARAM_TYPE`/2；世界 `schema_version ∉{1..5}` → `ERR_SCHEMA_VERSION_UNSUPPORTED`/2；绑定非法/成环 → `ERR_PARAM_TYPE`/2 或 `ERR_CYCLE_DETECTED`/1；`AssetRef` blob 缺失 → `RESTORE_FAIL`/5、摘要不符 → `HASH_MISMATCH`/6（带 `data.failed`）；派生溢出 → `EVAL_ERROR`/1；超护栏/8 MiB → `BUDGET_EXCEEDED`/3；原子写失败 → `PERSIST_FAIL`/1 |
| 只读保证 | 无 `--out` 时仅 stdout；全程零写 World、不追加事件、不消费预算 |

### 3.3 `scene mesh [--node <id>]`

| 项 | 契约 |
|---|---|
| 参数 | `--node <id>`（可选，`CanonStr`）。默认值：无（全量可派生投影）。约束：给定节点须存在且类型 ∈ `{Box, Mesh, Extrude}` |
| 成功码 | `SCENE_OK`，exit 0 |
| `data` 键序（`MeshData` = `SceneMeshReport`，4 键） | `1 mesh_count, 2 meshes, 3 source_hash, 4 scene_graph_hash`；`meshes[]` 元素 5 键 `node_id, source_kind, vertex_count, face_count, derived_hash`，按 `node_id` 升序（同节点多派生项按 `(node_id, derive_tag)` 升序，`FZ-83-07`） |
| 有/无 `--node` 行为 | **无 `--node`**：投影全部可派生项（`Box`→`box_mesh`、`Mesh(src=1)`→`box_mesh`、`Mesh(src=0)`→`asset_ref` 描述符项、`Extrude`→`extrude`），`mesh_count == meshes.len()`；**有 `--node`**：仅投影该节点对应项（`mesh_count` 为 0 或 1），即使该节点无派生项也返回 `SCENE_OK` + 空列表（不报错） |
| 失败路径 | 节点不存在 → `ERR_NODE_NOT_FOUND`/2；类型非 `Box`/`Mesh`/`Extrude` → `ERR_PARAM_TYPE`/2；绑定非法/成环 → `ERR_PARAM_TYPE`/2 或 `ERR_CYCLE_DETECTED`/1；blob 缺失/篡改 → `RESTORE_FAIL`/5 / `HASH_MISMATCH`/6（带 `data.failed`）；派生溢出/退化 → `EVAL_ERROR`/1；超护栏 → `BUDGET_EXCEEDED`/3 |
| 只读保证 | **零写盘**（无 `--out` 参数）、零写 World、不追加事件、不消费预算 |

### 3.4 `--out` 路径守卫与原子写（复用 `frame.rs`，零重复实现）

1. `--out` 空 → `ERR_PARAM_TYPE`（`guard_out_path` 首判）。
2. **直接复用** `cli/vloom/src/commands/frame.rs::guard_out_path(world_root, out)`：词法归一（`..`）与符号链接 `canonicalize` 双口径，落在 `<world>/.vibeloom/` 之下 → `ERR_PARAM_TYPE`（exit 2），零副作用；先于任何求值/写盘（`A-84-08`）。
3. **直接复用** `frame.rs::write_export_file(out, &scene_graph_json)`：`<out>.tmp-<pid>` → `write_all` → `sync_all` → `rename` → 读回逐字节比对 → 父目录 fsync（尽力）；任一步失败 → 删 tmp → `PERSIST_FAIL`（exit 1），原目标文件字节不变、无 `.tmp-*` 残留。
4. 体积预检：`scene_graph_json()` 序列化后 `> 8_388_608` B → `BUDGET_EXCEEDED`（exit 3），不产半截文件、不建 tmp。
5. 检查次序唯一（`A-84-08`）；`--pretty` 不影响写盘字节——写盘始终传 `scene_graph_json()`（紧凑单行 + 末尾恰一个 LF），`--pretty` 只作用于 stdout 的 `succeed(..., pretty)`（`A-84-10`）。

### 3.5 stdout / stderr 分工与退出码

| 通道 | 成功 | 失败 |
|---|---|---|
| stdout | `{ok:true, code:"SCENE_OK", data:{…}, error:null}`（`--pretty` 可排版） | `{ok:false, code, data:null\|{…}, error:"…"}`（`--pretty` 可排版） |
| stderr | 空 | `fail_error`/`fail_data` 均额外 `eprintln!("{code}")`；clap 解析错误走 clap 默认（stderr、exit 2、非 JSON 包装） |
| 退出码 | 0 | `VlimoError::exit_code()`：0/1/2/3/4/5/6（`docs/26 §3.4`、`docs/81 §5.1`、`docs/83 §7.3`） |

---

## 四、输入输出 JSON 契约

> **示例声明**：本节所有示例的哈希均为**占位符**（写作 `0x…`，代表 `0x` + 64 位小写 hex），**「示意，非黄金值」，禁止作 `GH-F6-*` 回填**；示例为可读排版，实际写盘/stdout 的 `data.scene_graph` 与 `--out` 文件为**紧凑单行 + 末尾恰一个 LF**（§4.5）。

### 4.1 成功返回体示例（示意，非黄金值）

`scene describe --out /tmp/f6.scene_graph.json`（8 键 `data`）：
```jsonc
{ "ok": true, "code": "SCENE_OK", "data": {
  "scene_graph_hash": "0x…",           // 占位：64 位小写 hex，示意非黄金值
  "source_hash": "0x…",                // 占位：= world.hash()
  "world_schema_version": 5,
  "scene_graph_schema_version": 1,
  "node_count": 6,
  "derived_mesh_count": 3,
  "out": "/tmp/f6.scene_graph.json",   // 仅 --out 时存在；回显用户传入路径
  "scene_graph": { /* 见 §4.3 完整 14 键对象 */ }
}}
```

`scene describe`（无 `--out`）：同上但**无 `out` 键**（7 键 `data`）。

`scene mesh`（无 `--node`，4 键 `data`）：
```jsonc
{ "ok": true, "code": "SCENE_OK", "data": {
  "mesh_count": 2,
  "meshes": [
    { "node_id": "n3", "source_kind": "box_mesh", "vertex_count": 8, "face_count": 12, "derived_hash": "0x…" },
    { "node_id": "n5", "source_kind": "extrude",  "vertex_count": 8, "face_count": 12, "derived_hash": "0x…" }
  ],
  "source_hash": "0x…",
  "scene_graph_hash": "0x…"
}}
```

### 4.2 失败返回体示例（唯一形状，`A-84-04`）

**① 无 `data`（默认，绝大多数失败，`fail_error` → `data:null`）**
```jsonc
{ "ok": false, "code": "ERR_PARAM_TYPE", "data": null, "error": "ERR_PARAM_TYPE" }
```

**② 带 `data`（仅 `HASH_MISMATCH`，`fail_data`）**
```jsonc
{ "ok": false, "code": "HASH_MISMATCH",
  "data": { "failed": "blob:0x…" },     // 占位 sha256；locator 不含绝对路径
  "error": "asset blob digest mismatch" }
```
locator 取值域：`scene_graph_hash` / `source_hash` / `derived_hash` / `blob:<0x64hex>`；其余任何失败（含 L1 结构/规范化、浮点 token、路径守卫、写盘失败、预算超限、绑定错、派生溢出、verify 断言失败）**除 verify 的 `data` 约定外一律 `data:null`**，且 `error` 为一行业务描述、不含绝对路径/环境变量/主机名。

### 4.3 `SceneGraphDescription` 示例（真实结构 + 占位哈希，示意非黄金值）

下方展示**顶层 14 键 + 各子对象真实字段结构**（`render_hints` 存在形态；各数组仅列代表元素，实际写盘须按 `node_id` 升序完整展开且紧凑单行）：
```jsonc
{
  "format_version": 1,
  "scene_graph_schema_version": 1,
  "world_schema_version": 5,
  "source_hash": "0x…",
  "scene_graph_hash": "0x…",
  "units": { "length": "mm", "time": "ms", "fixed_scale": 1000 },
  "nodes": [
    { "node_id": "n3", "kind": "shape2d", "params": { "h": 500, "kind": 0, "w": 1000, "x": 0, "y": 0 } },
    { "node_id": "n4", "kind": "extrude", "params": { "bevel": 50, "depth": 200 } }
  ],
  "shape2d": [
    { "node_id": "n3", "kind": "rect", "data": { "h": 500, "w": 1000, "x": 0, "y": 0 } }
  ],
  "transform": [
    { "node_id": "n7", "bind": "", "tx": 100, "ty": 200, "tz": 0, "rx": 0, "ry": 0, "rz": 90000, "sx": 1000, "sy": 1000, "sz": 1000 }
  ],
  "material": [
    { "node_id": "n8", "r": 255, "g": 0, "b": 128, "a": 255, "metallic": 500, "roughness": 750, "tex": 0, "tex_len": 0, "tex_sha256": "" }
  ],
  "uv": [
    { "node_id": "n9", "us": 2000, "ut": 2000, "ou": 0, "ot": 0 }
  ],
  "mesh_refs": [
    { "node_id": "n6", "src": 1, "kind": "box", "sha256": "", "byte_len": 0, "av": 0, "sx": 1000, "sy": 1000, "sz": 1000 }
  ],
  "derived_meshes": [
    {
      "node_id": "n3", "source_kind": "box_mesh", "derive_tag": 101,
      "vertex_count": 8, "face_count": 12,
      "vertices": [[0,0,0],[1000,0,0],[0,1000,0],[1000,1000,0],[0,0,1000],[1000,0,1000],[0,1000,1000],[1000,1000,1000]],
      "faces": [[0,2,1],[0,3,2],[4,5,7],[4,7,6],[0,1,5],[0,5,4],[2,6,7],[2,7,3],[0,4,6],[0,6,2],[1,3,7],[1,7,5]],
      "params": { "sx": 1000, "sy": 1000, "sz": 1000 },
      "derived_hash": "0x…"
    }
  ],
  "render_hints": { "backend_hint": "svg-dom-fallback", "line_width": 1 }
}
```
- 键序为**声明序**（顶层与嵌套 DTO）；`nodes[].params`、`shape2d[].data`、`derived_meshes[].params` 等嵌套对象内键按 **UTF-8 字节序升序**（`FZ-83-01`）；全部数组按 `node_id` 字节序升序，`derived_meshes` 按 `(node_id, derive_tag)` 升序（`FZ-83-07`）。
- 零 `null`：空真值用固定哨兵 `bind=""`、`tex_sha256=""`、`tex_len=0`、`sha256=""`、`byte_len=0`、`av=0`、`sx/sy/sz=0`；可选 `render_hints` 用键省略表达（`FZ-83-04`）。
- 空场景图（空 v5 世界或 v1~4 无 F6 节点）：7 个数组均 `[]`，`scene_graph_hash` 为确定性空真值，`SCENE_OK`/exit 0（EX-F6-14）。

### 4.4 `DerivedMesh` 示例（9 键，占位 `derived_hash`，示意非黄金值）

以 `Box(x=0,y=0,z=0,sx=1000,sy=1000,sz=1000)` 派生的 `derive_tag=101` 为例（8 顶点/12 面固定表，`docs/82 §6.1`、`docs/83 §5.2`）：
```jsonc
{
  "node_id": "n3", "source_kind": "box_mesh", "derive_tag": 101,
  "vertex_count": 8, "face_count": 12,
  "vertices": [[0,0,0],[1000,0,0],[0,1000,0],[1000,1000,0],[0,0,1000],[1000,0,1000],[0,1000,1000],[1000,1000,1000]],
  "faces": [[0,2,1],[0,3,2],[4,5,7],[4,7,6],[0,1,5],[0,5,4],[2,6,7],[2,7,3],[0,4,6],[0,6,2],[1,3,7],[1,7,5]],
  "params": { "sx": 1000, "sy": 1000, "sz": 1000 },
  "derived_hash": "0x…"                // 占位：23B 域 + 101:LeU32 + DerivedMeshPreimage 8 字段，示意非黄金值
}
```
四组 `derive_tag` 与 `params` 精确键集合（`FZ-83-01`/`FZ-83-07`）：`101`→`{"sx","sy","sz"}`（8 顶点/12 面）；`102`→`{"bevel","contour_kind","depth"}`（`contour_kind=0`，8/12）；`103`→同键集（`contour_kind=2`，`2n` 顶点/`2(n-1)` 面，不封口）；`104`→`{"av","h0","h1","h2","h3","kind","len"}`（0 顶点/0 面描述符项）。

### 4.5 JSON 解析严格性（唯一归因表，`A-84-06`）

F6 **CLI 无外部场景图 JSON 输入参数**；L1~L5 严格性在 **Web 加载 F6 描述**（§八）与 **CLI 产出字节自检/verify** 两侧生效。任一输入特征归因如下（与 `docs/83 §7.2`、`docs/75 §6.4` 同口径）：

| 输入特征 | 归因层（`docs/83 §7`） | 结果 | 备注 |
|---|---|---|---|
| 非法 UTF-8 / BOM / 非法 JSON / 顶层非 object / 递归深度超 `serde_json` 默认上限 | L1-1 | `ERR_SCHEMA_INVALID` | 禁 `disable_recursion_limit` |
| 未知字段 / 缺字段 / 多键 / 顶层键序异常 | L1-2 | `ERR_SCHEMA_INVALID` | 14 键闭合（`render_hints` 可选）；`additionalProperties:false` 同口径 |
| 类型错 / 非整数 token（`1.0`、科学计数、`NaN`、`Infinity`）/ 整数宽度越界（`FZ-83-02`） | L1-3 | `ERR_SCHEMA_INVALID` | `serde_json` 会接受 `1.0`，须整数判定 + L1-4 兜住 |
| hex 大写 / 缺 `0x` / 长度≠64 / 空串用于 `*_hash` / `node_id` 违 `CanonStr` / 出现 `null` | L1-3 | `ERR_SCHEMA_INVALID` | 正则前置 `^0x[0-9a-f]{64}$`；空真用哨兵 |
| **重复键** | L1-4（规范化生效） | `ERR_SCHEMA_INVALID` | `serde_json` 默认后者覆盖；重序列化后 bytes 不等 → 拒（不另设重复键检测器，单一判据源） |
| 键重排 / 缩进 / 多余空格 / CRLF / 多 LF / 无 LF / 非 ASCII 转义差异 | L1-4 | `ERR_SCHEMA_INVALID` | `canonical_json(解析后 DTO) + "\n"` 逐字节等于原字节 |
| `format_version≠1` / `scene_graph_schema_version≠1` / `world_schema_version∉{1..5}` | L1-5 | `ERR_SCHEMA_INVALID` / `ERR_SCHEMA_VERSION_UNSUPPORTED` | 版本位独立（§九、`docs/83 §9.3`） |
| 数组排序/唯一/一一对应错、`points.len()≠n`、`vertex_count/face_count` 不符、空真用 `null` | L1-6 | `ERR_SCHEMA_INVALID` | 7 个数组升序唯一 |
| `scene_graph_hash` 重算不符（CLI 侧另验 `source_hash==world.hash()`） | L1-7 | `HASH_MISMATCH`（+ `data.failed`） | Web 侧仅重算 `scene_graph_hash`（`A-84-06`、`D-84-04`） |
| `faces` 索引越界 / `vertices` 坐标越 `[-1e9,2e9]` / `units.fixed_scale≠1000` / `render_hints` 键集错 | L1-8 | `ERR_SCHEMA_INVALID` | 超规模护栏归 `BUDGET_EXCEEDED` |
| Web 顶层判别不符（F4/F6 混淆） | L1-9 | `ERR_SCHEMA_INVALID` | 按 `scene_hash` vs `scene_graph_hash` 互斥 |
| 6 节点参数/绑定/资产摘要/派生溢出/输出体积/路径 | L2~L5 | 见 §5.2 | 权威判据以 L1~L5 为准，JSON Schema 仅文档化/自检（`FZ-83-08`） |

### 4.6 `FZ-83-01..08` 逐条落为契约条款

| 冻结项 | 契约条款落点 |
|---|---|
| `FZ-83-01` 嵌套对象键序 = UTF-8 字节序 | §4.3、§4.4 示例键序；§4.5 L1-4 规范化断言；`D-84-02` 采用 `{"bevel","contour_kind","depth"}` |
| `FZ-83-02` 整数宽度与浮点 token 判定 | §4.5 L1-3 + L1-4；浮点 token → `ERR_SCHEMA_INVALID` |
| `FZ-83-03` 预映像哈希字段为 `"0x"+64 小写` 字符串 | §4.2 locator、§4.3 `source_hash`/`scene_graph_hash`、§4.4 `derived_hash` 形态；§4.5 L1-3 |
| `FZ-83-04` `render_hints` 缺省与导出行为 | §4.3 `render_hints` 可选；CLI 导出恒写 `{"backend_hint":"svg-dom-fallback","line_width":1}`，verify 侧 `None` 时规范化后省略该键；`scene_graph_hash` 不受其影响 |
| `FZ-83-05` polyline 结构化点键闭合 | §4.5 L1-2 引用 `validate_f6_params` 结构闭合；错误 → `ERR_PARAM_TYPE`（`n>4096` → `BUDGET_EXCEEDED`） |
| `FZ-83-06` 校验层次与静态门禁码退出码 | §5.1、§5.2 逐档映射；静态门禁 `MODULE_REJECTED`/`NON_DETERMINISTIC_CLOCK_READ` 按 exit 1（F6 不改 `error.rs`） |
| `FZ-83-07` `derived_meshes` 排序与 `derived_hash` 前缀 | §3.3 `meshes[]` 排序、§4.4 四组 `derive_tag`；`derived_hash` 前缀 `101..104` 与 `scene_graph_hash` 前缀 `1` 必不相等 |
| `FZ-83-08` JSON Schema 能力边界 | §4.5 表头 + `A-84-06`：schema 仅文档化/生成期自检/测试断言，权威判据以 L1~L5 为准，键序由 L1-4 兜住 |

---

## 五、参数 / 边界 / 错误映射总表

### 5.1 `EX-F6-01..14` → 命令 / code / disc / exit / data

| EX | 场景 | 触发条件 | code（disc） | exit | data |
|---|---|---|---|---|---|
| EX-F6-01 | schema 版本非法 | `init --schema-version 6` 或非 `{1..5}` | `ERR_SCHEMA_INVALID`(0) | 2 | `null`（目录未创建） |
| EX-F6-02 | 节点类型未知 / 参数非法 | `--type` 未命中或 6 类节点缺键/多键/越界 | `ERR_NODE_TYPE_UNKNOWN`(1) / `ERR_PARAM_TYPE`(3) | 2 | `null` |
| EX-F6-03 | 低版本世界提交 F6 节点 | v1~4 世界提交 disc 13..18 | `ERR_SCHEMA_VERSION_UNSUPPORTED`(17) | 2 | `null` |
| EX-F6-04 | 绑定非法 / 循环依赖 | `Extrude.contour` 缺失/非 `Shape2D`；`Transform.input` 类型错；成环 | `ERR_PARAM_TYPE`(3) / `ERR_CYCLE_DETECTED`(4) | 2 / 1 | `null` |
| EX-F6-05 | 节点不存在 / 不可派生 | `scene mesh --node` 不存在或非 `Box`/`Mesh`/`Extrude` | `ERR_NODE_NOT_FOUND`(2) / `ERR_PARAM_TYPE`(3) | 2 | `null` |
| EX-F6-06 | `AssetRef` 缺失 / 篡改 | `Mesh`/`Material` 的 `sha256` 无 blob 或 blob 摘要不符 | `RESTORE_FAIL`(9) / `HASH_MISMATCH`(10) | 5 / 6 | `null` / `{"failed":"blob:<0x…>"}` |
| EX-F6-07 | 派生溢出 / 几何退化 | 派生 i128→i64 溢出、退化、非法顶点、`bevel>=depth`、非 rect/polyline 轮廓 | `EVAL_ERROR`(14) | 1 | `null` |
| EX-F6-08 | 超规模护栏 | 顶点/派生网格/节点/`--out` 体积超 `docs/83 §8.1` | `BUDGET_EXCEEDED`(6) | 3 | `null`（无半截文件） |
| EX-F6-09 | 路径越界 / 路径守卫 | `--out` 落 `<world>/.vibeloom/` 之内 | `ERR_PARAM_TYPE`(3) | 2 | `null` |
| EX-F6-10 | 产物写失败 | `--out` 父目录不存在/无权限/磁盘满/rename 失败 | `PERSIST_FAIL`(12) | 1 | `null`（无 `.tmp`） |
| EX-F6-11 | 场景图描述非法 / 哈希不符 | 缺字段/多字段/含浮点/键序异常/`scene_graph_hash` 或 `source_hash` 不符 | `ERR_SCHEMA_INVALID`(0) / `HASH_MISMATCH`(10) | 2 / 6 | `null` / `{"failed":"scene_graph_hash"\|"source_hash"}` |
| EX-F6-12 | Web 版本不匹配 / XSS 输入 | Web `world_schema_version∉{1..5}` 或 `scene schema_version` 不支持或注入字符 | CLI 按版本口径报错；Web 拒绝加载或安全转义 | — | Web 不产 CLI 体 |
| EX-F6-13 | 静态门禁命中 | 投影层写 World / 浮点或布局进逻辑投影 / 壁钟 | `MODULE_REJECTED`(13) / `NON_DETERMINISTIC_CLOCK_READ`(15) | 1（`FZ-83-06`） | `null`（CI 阻断） |
| EX-F6-14 | 空世界 / 无 F6 节点 | 空 v5 世界或 v1~4 世界无 F6 节点 | `SCENE_OK`（成功码） | 0 | 空场景图 / `meshes:[]` |

### 5.2 全量错误码映射与「是否带 `data`」（与 `docs/81 §5.1`、`docs/83 §7.3` 逐行一致）

| code | disc | exit | 触发条件（F6 场景） | 带 `data`？ |
|---|---|---|---|---|
| `ERR_SCHEMA_INVALID` | 0 | 2 | 场景图描述 JSON 缺/多字段/类型错/浮点/键序异常；`init` 越界版本含 6；非法场景图描述；`Mesh`/`Material` blob 格式不符 | 否（`null`） |
| `ERR_NODE_TYPE_UNKNOWN` | 1 | 2 | `--type` 非法/未知节点类型 | 否 |
| `ERR_NODE_NOT_FOUND` | 2 | 2 | `scene mesh --node` 指向不存在节点；悬空边 | 否 |
| `ERR_PARAM_TYPE` | 3 | 2 | 6 节点键集合/单键约束不符、`kind`/`src` 越界、`--node` 非可派生类型、`Transform`/`Material`/`UV` 绑定类型非法、`Extrude` 端口绑定非 `Shape2D`、旋转/缩放/UV 越界、`--out` 落 `.vibeloom/`（路径守卫） | 否 |
| `ERR_CYCLE_DETECTED` | 4 | 1 | `Extrude`/`Transform` 绑定构成依赖环 | 否 |
| `BUDGET_EXCEEDED` | 6 | 3 | 节点数/图元顶点数/派生网格规模/`--out` 体积超限 | 否 |
| `BUDGET_QUEUED` | 7 | 3 | 命令预算耗尽需排队（既有口径，F6 只读命令不触发） | 否 |
| `VALIDATE_FAIL` | 8 | 4 | verify 断言失败 / 负例不符 | verify 自有 `data`（§7.5）；其余否 |
| `RESTORE_FAIL` | 9 | 5 | 快照损坏 / `AssetRef` 对应 blob 缺失或不可读（含符号链接） | 否 |
| `HASH_MISMATCH` | 10 | 6 | `scene_graph_hash`/`source_hash`/派生哈希/`AssetRef` 摘要不符或篡改 | **是**：`{"failed":"<locator>"}`（`A-84-04`） |
| `PERSIST_FAIL` | 12 | 1 | `--out` 原子写/rename 失败/无权限 | 否（无 `.tmp`） |
| `MODULE_REJECTED` | 13 | 1 | 投影层写 World / 布局或渲染设置进逻辑投影（静态门禁） | 否 |
| `EVAL_ERROR` | 14 | 1 | `Box→Mesh`/`Extrude` 派生溢出或几何退化 | 否 |
| `NON_DETERMINISTIC_CLOCK_READ` | 15 | 1 | 壁钟读取 / 浮点混入确定性路径（静态门禁） | 否 |
| `ERR_SCHEMA_VERSION_UNSUPPORTED` | 17 | 2 | v1~4 世界提交 disc 13..18；场景图描述版本不支持 | 否 |

> disc 5 `ERR_TICKS_INVALID`、disc 11 `ABI_VERSION_MISMATCH` 未涉及、零改动；disc 16 占位永不复用；成功码 `SCENE_OK`（非枚举成员）、`verify --scenario f6-scene-geometry` 成功 `REPLAY_MATCH`。**全部失败零副作用**（`world.bin`/`events.log` 字节不变、无半截产物、无 `.tmp-*` 残留）。

### 5.3 参数与护栏边界归码（引用 `docs/83 §4`、`§8.2` 逐条可测）

| 维度 | 值域/阈值（单源 `vibeloom-world::types` + `vibeloom-scene::limits`） | 越界归码 |
|---|---|---|
| 坐标/尺寸/半径/depth/平移 | `SCENE_COORD_LIMIT = 1_000_000_000` mm | `ERR_PARAM_TYPE`/2 |
| 旋转/缩放/UV scale | `±360_000` millidegree；`[1,1_000_000]` milli-scale | `ERR_PARAM_TYPE`/2 |
| polyline 点数 | `n ∈ [2,4096]`；`n<2`→`ERR_PARAM_TYPE`，`n>4096`→`BUDGET_EXCEEDED` | 见左 |
| 节点/派生网格/顶点/面/JSON | `4096` 节点、`4096` 派生、`8192` 顶点/网格、`16384` 面/网格、`8_388_608` B（8 MiB） | `BUDGET_EXCEEDED`/3 |
| `AssetRef.len` | `[1, ASSET_MAX_BYTES=8_388_608]` | `ERR_PARAM_TYPE`/2；blob 缺失 `RESTORE_FAIL`/5；摘要不符 `HASH_MISMATCH`/6 |
| 命令预算 | `256 / 10000`（不变） | 沿用既有口径 |

---

## 六、只读断言与确定性断言清单（逐条可脚本化）

### 6.1 只读取值断言（对 `scene describe` 无/`--out`、`scene mesh` 有/无 `--node`，调用前后逐项不变）

| # | 断言项 | 取值方式 |
|---|---|---|
| R1 | `<world>/.vibeloom/world.bin` 字节（sha256） | `sha256sum` |
| R2 | `<world>/.vibeloom/events.log` 字节（sha256）与**行数** | `sha256sum` + `wc -l`（不追加事件） |
| R3 | 逻辑哈希 | `vloom hash --world <w>` 输出 `data.hash`（前后相等） |
| R4 | `tick` / `rng.state` / `eval_mode` | `graph --format json` 或 `query`（等价形式：前后 `hash` 相同） |
| R5 | `pending_commands` 条数 | 由 `world.bin` 反解或「`hash` 相同」间接证明；`describe`/`mesh` 忽略 pending |
| R6 | `assets/` 目录**文件列表与每个文件字节** | `ls -1` + `sha256sum`（缺目录时断言仍不存在） |
| R7 | 7 项基线向量综合 | R1+R3+R4+R5+R2+R6 + `eval_mode` 逐项相等（`docs/81 §7.5` 硬退出条件 3） |
| R8 | `<world>` 目录树无新增文件（含 `*.tmp-*`） | `find` 前后 diff |

### 6.2 确定性与写盘断言

| # | 断言 | 判据 |
|---|---|---|
| D1 | 同参两次 `scene describe`（含独立进程）字节相同 | `scene_graph_hash`、`source_hash`、`data.scene_graph`、stdout 逐字节相同 |
| D2 | 同参两次 `scene mesh` 字节相同 | `MeshData` 全字段逐字节相同 |
| D3 | `canonical_json(data.scene_graph) + "\n"` == `--out` 文件 | 逐字节（紧凑重序列化，不受 `--pretty` 影响） |
| D4 | `--pretty` 不改变任何写盘字节 | 加/不加 `--pretty` 两次 `--out` 文件 sha256 相等 |
| D5 | 变更/省略 `render_hints` 不改变 `scene_graph_hash` | 单测（FZ-83-04、`FV-F6-14`） |
| D6 | 只读命令**不消费预算** | `--budget 1` 下连续多次 `describe`/`mesh` 仍成功；预算计数前后不变 |
| D7 | `--out` 失败无 `.tmp-*` 残留、原目标文件字节不变 | 写失败注入（无权限/父目录不存在/rename 失败）；`PERSIST_FAIL` + R8 |
| D8 | `--out` 路径守卫拒绝 | `--out <world>/.vibeloom/x`（含 `..`/符号链接变体）→ `ERR_PARAM_TYPE`/2、零写 |
| D9 | 失败零副作用 | §5.2 任一行失败后 R1~R8 逐项不变、无半截文件 |
| D10 | 派生与场景图无浮点 token / 无排除项 | JSON 文本扫描无 `.` 数字浮点/`e` 科学计数/`NaN`/`Infinity`；无时间戳/绝对路径/主机名/`render_settings`/布局字段 |

---

## 七、契约测试矩阵

> 库层 `TC-F6-L-01..20`（20 条，`vibeloom-scene` / `vibeloom-contract` / `vibeloom-world` 单测，`cargo test --workspace --locked`）＋ CLI 层 `TC-F6-C-01..30`（30 条，`cli/vloom/tests/f6_cli.rs` + `tests/qa/09_f6_scene_geometry.sh`）＋ Web 层 `TC-F6-W-01..06`（6 条，`web/tests/scene_graph.test.mjs`）= **56 条契约测试用例**。全部只写断言与判据，不含业务代码；映射 `docs/81 §9.2 T-F6-01..26` 与 `docs/83 §10.3 FV-F6-01..16`。

### 7.1 库层（`TC-F6-L-01..20`）

| TC-ID | 层/入口 | 输入或操作 | 期望（code / 字段断言） |
|---|---|---|---|
| `TC-F6-L-01` | `world::types` | `NodeType` 13..18 `as u32` / `code_name` / `from_code_name` / `min_schema_version` / `input_ports` | `13..18` / 6 名大小写不敏感 / `5` / `Shape2D,Mesh,Material,UV` 无端口、`Transform=["input"]`、`Extrude=["contour"]` |
| `TC-F6-L-02` | `world::world` | `SCHEMA_VERSION_SUPPORTED` / `DEFAULT_SCHEMA_VERSION` / `check_schema_version` | `[1,2,3,4,5]` / `5` / v1~4 提交 disc 13..18 → `ERR_SCHEMA_VERSION_UNSUPPORTED` |
| `TC-F6-L-03` | `world::types` | 6 类节点 `validate_f6_params` 缺键/多键/判别越界/点键不连续 | 全 `ERR_PARAM_TYPE`；`polyline.n=4097`→`BUDGET_EXCEEDED`；旧 13 类分支逐行不变 |
| `TC-F6-L-04` | `world::types` | 6 类节点逐键边界（`docs/83 §4.1..4.6`、`§8.2 #3..#14`） | 边界合法；越界 `ERR_PARAM_TYPE` |
| `TC-F6-L-05` | `world::types` | `param_names()` 6 类基础键并集 UTF-8 字节序 | 与 `docs/82 §5.11`、`docs/83 §4.8` 逐项一致 |
| `TC-F6-L-06` | `asset::refs` | `h_from_sha256`/`sha256_from_h` 双向 + 样例 `S-F5-GLTF`/`S-F5-PNG` | 32B 恒等；`h0..h3` 对齐 `docs/82 §11.1`（非黄金值） |
| `TC-F6-L-07` | `scene::binding` | `Extrude.contour` 绑 `rect`/`polyline`/`circle`/`line`/缺失/类型错/成环；`Transform.input` 类型错/成环 | 前两者通过；`circle`/`line`→`EVAL_ERROR`；缺失/类型错→`ERR_PARAM_TYPE`；成环→`ERR_CYCLE_DETECTED` |
| `TC-F6-L-08` | `scene::binding` | `Mesh(src=0)`/`Material(tex=1)` blob 缺失/符号链接/格式不符/摘要篡改 | `RESTORE_FAIL` / `RESTORE_FAIL` / `ERR_SCHEMA_INVALID` / `HASH_MISMATCH` |
| `TC-F6-L-09` | `scene::derive` | `Box→Mesh` 与 `Mesh(src=1)` 8 顶点/12 面固定表逐坐标 | 与 `docs/83 §5.2` 表一致；`derive_tag=101`、`params={"sx","sy","sz"}` |
| `TC-F6-L-10` | `scene::derive` | `Extrude` rect（`102`）与 polyline（`103`）派生 | rect 8/12；polyline `2n`/`2(n-1)` 不封口；`bevel` 记入哈希不改拓扑；`bevel>=depth`→`EVAL_ERROR` |
| `TC-F6-L-11` | `scene::derive` | `Mesh(src=0)` 派生项（`104`） | `source_kind="asset_ref"`、0 顶点/0 面、`params` 7 键全整数 |
| `TC-F6-L-12` | `scene::derive` | 派生 i128 溢出 / 坐标超 `[-1e9,2e9]` / 顶点面超护栏 | `EVAL_ERROR` / `BUDGET_EXCEEDED`，零副作用 |
| `TC-F6-L-13` | `scene::hash` | 域串长度/hex/七域互斥；`derived_hash` 与 `scene_graph_hash` 前缀 | `23` / `5649…5631`；同输入下必不相等（`1` vs `101..104`） |
| `TC-F6-L-14` | `scene::hash` | `scene_graph_hash` 12 字段预映像 + 字节恒等式（`docs/83 §6.5`） | 恒等式成立；改 `format_version`/`source_hash` 必变；改/省 `render_hints` 必不变 |
| `TC-F6-L-15` | `scene::scene_graph` | `SceneGraphDescription` 14 顶层 + 55 嵌套字段槽键序/排序/零 `null`/单 LF | 与 `docs/83 §6.2/§6.3`、`§11.1` Schema 一致（`D-84-01`） |
| `TC-F6-L-16` | `contract::scene` | `SceneApi` 3 方法 `impl` 体静态断言 + 未 init 目录只读调用 | 零 `self.` 写操作；`project_scene_graph`/`scene_graph_json` 只产 DTO/String，不写盘 |
| `TC-F6-L-17` | `contract::scene` | `scene_meshes(None)` / `(Some(n3))` / `(Some(n5))` / `(Some(不存在))` / `(Some(Shape2D))` | 全量 / 单项 / 单项 / `ERR_NODE_NOT_FOUND` / `ERR_PARAM_TYPE`；`meshes[]` 5 键摘要 |
| `TC-F6-L-18` | `contract::scene` | `scene_graph_json` 空 v5 世界 / 8 MiB+1 序列化 | 合法空真 14 键；`BUDGET_EXCEEDED` |
| `TC-F6-L-19` | `constraint` | L1-1..L1-9 逐项负例（重复键/浮点/缩进/键重排/CRLF/多 LF/无 LF/大写 hex/`null`/未知键） | 全 `ERR_SCHEMA_INVALID`（`A-84-06`、`FZ-83-02`/`08`） |
| `TC-F6-L-20` | `constraint` | 7 项基线向量在 3 方法调用前后 | 逐项相等；零预算、零事件、零 `&mut World` |

### 7.2 CLI 层（`TC-F6-C-01..30`）

| TC-ID | 命令 | 输入/操作 | 期望（code / exit / data 关键断言） |
|---|---|---|---|
| `TC-F6-C-01` | `init` | 默认 / `--schema-version 1..5` / `6` | 默认 `5`；`1..4` 复现 `GH-01/02/P3-00/F5-00`；`6`→`ERR_SCHEMA_INVALID`/2 不建目录 |
| `TC-F6-C-02` | `node add` | v5 提交 6 类节点正例 + v4 提交 `shape2d` | v5 成功；v4 → `ERR_SCHEMA_VERSION_UNSUPPORTED`/2 零副作用 |
| `TC-F6-C-03` | `node add` | 6 类节点缺键/多键/判别越界/旋转缩放 UV 越界 | `ERR_PARAM_TYPE`/2 零副作用 |
| `TC-F6-C-04` | `node add` | `polyline.n=4096`（正）/ `n=4097`（负）/ 点键不连续 | 正例成功；`4097`→`BUDGET_EXCEEDED`/3；不连续→`ERR_PARAM_TYPE`/2 |
| `TC-F6-C-05` | `node add` + `link` | `Extrude.contour` 绑 `rect` / `polyline` / `circle` / `line` / 缺失 / 成环 | 前两者可派生；`circle`/`line`→`EVAL_ERROR`/1；缺失/类型错→`ERR_PARAM_TYPE`/2；成环→`ERR_CYCLE_DETECTED`/1 |
| `TC-F6-C-06` | `scene describe` | 空 v5 世界 | `SCENE_OK`/0；7 数组 `[]`；`data` 7 键（无 `out`）；空真 `scene_graph_hash` |
| `TC-F6-C-07` | `scene describe` | `docs/82 §11.1` 样例世界（`n1..n9`） | `SCENE_OK`/0；`data` 8 键（`--out`）；`source_hash==world.hash()`；`node_count=6` |
| `TC-F6-C-08` | `scene describe` | 同参两次 + `data.scene_graph` vs `--out` 文件 | `scene_graph_hash`/`source_hash`/stdout/文件逐字节相同；`D3` 成立 |
| `TC-F6-C-09` | `scene describe` | 加/不加 `--pretty` 两次导出 | 写盘字节相同（stdout 排版不同）；`scene_graph_hash` 不变 |
| `TC-F6-C-10` | `scene describe --out` | `<world>/.vibeloom/x`、`..` 变体、符号链接指向 `.vibeloom` | 全 `ERR_PARAM_TYPE`/2，零写 |
| `TC-F6-C-11` | `scene describe --out` | 已存在目录 / 父目录不存在 / 无权限 / rename 注入失败 | `PERSIST_FAIL`/1，无 `.tmp-*`、原文件字节不变 |
| `TC-F6-C-12` | `scene describe --out` | 序列化 > 8 MiB | `BUDGET_EXCEEDED`/3，不产半截文件、无 `.tmp` |
| `TC-F6-C-13` | `scene describe` | 存在 `pending_commands` | 输出与 pending 前一致（忽略 pending） |
| `TC-F6-C-14` | `scene describe` | 字段/无浮点/排除项扫描 | 14 键闭合；无浮点 token；无时间戳/绝对路径/主机名/`render_settings`/布局字段 |
| `TC-F6-C-15` | `scene describe` | 篡改 `scene_graph_hash` 或 `source_hash` 的场景图描述（Web/verify 加载路径） | `HASH_MISMATCH`/6 + `data.failed` 定位，不修复 |
| `TC-F6-C-16` | `scene mesh` | 无 `--node`（样例世界） | `SCENE_OK`/0；`data` 4 键；全量可派生项按 `node_id` 升序；摘要 5 键 |
| `TC-F6-C-17` | `scene mesh --node` | `--node n3`（Box）/ `--node n5`（Extrude）/ `--node n6`（Mesh） | 各仅 1 项；`mesh_count=1`；`derived_hash` 与 `describe` 同源 |
| `TC-F6-C-18` | `scene mesh --node` | `--node n99`（不存在）/ `--node n4`（Shape2D） | `ERR_NODE_NOT_FOUND`/2 / `ERR_PARAM_TYPE`/2 |
| `TC-F6-C-19` | `scene mesh --node` | 指向无可派生项但合法类型的节点（如全量中无该项） | `SCENE_OK`/0、`mesh_count=0`、`meshes:[]`（不报错） |
| `TC-F6-C-20` | `scene describe` / `mesh` | 前后 7 项基线向量 + 目录树 diff | R1~R8 逐项不变；零预算、零事件 |
| `TC-F6-C-21` | `scene describe` / `mesh` | `--budget 1` 下连续多次只读 | 全成功，不消费预算（D6） |
| `TC-F6-C-22` | `Mesh`/`Material` | blob 缺失 / 符号链接 / 摘要篡改后 `describe` | `RESTORE_FAIL`/5 / `RESTORE_FAIL`/5 / `HASH_MISMATCH`/6（带 `data.failed`） |
| `TC-F6-C-23` | `Extrude`/`Box` 派生 | `bevel>=depth` / i128 溢出 / `circle` 轮廓 | `EVAL_ERROR`/1，零副作用 |
| `TC-F6-C-24` | 错误码矩阵 | EX-F6-01..14 逐行负例 | code/disc/exit/`data` 形状与 §5.1/§5.2 逐项命中 |
| `TC-F6-C-25` | 版本边界 | `init --schema-version 5` 合法、旧负向测试 `5→6`（C-11） | `5` 成功、`6`→`ERR_SCHEMA_INVALID`/2 不建目录 |
| `TC-F6-C-26` | 旧 30 叶命令 | `preview`/`frame`/`export`/`asset`/`bundle`/`verify` 回归 | 参数与输出零漂移；`GH-F4-00~02`/`GH-F5-00~04` 零漂移 |
| `TC-F6-C-27` | `verify` | `verify --scenario f6-scene-geometry` | `REPLAY_MATCH`/0；`passed=true`；7 项基线不变 |
| `TC-F6-C-28` | 注入缺陷 | §7.7 的 10 类注入逐项 | CI 必失败（命中预期门禁） |
| `TC-F6-C-29` | 黄金值 | `python3 scripts/gen_gh_f6.py --check` 与 Rust 实测比对 | `GH-F6-00..05` 逐字符一致后才回填（禁预填） |
| `TC-F6-C-30` | 端到端 QA | `tests/qa/09_f6_scene_geometry.sh` | 零写 diff + 负例 + `scene_graph_hash` 跨进程一致；`01~08` 全回归 |

### 7.3 Web 层（`TC-F6-W-01..06`）

| TC-ID | 项 | 输入/操作 | 期望 |
|---|---|---|---|
| `TC-F6-W-01` | 版本文案 | `SUPPORTED_WORLD_SCHEMA_VERSIONS` / 文案 | `[1,2,3,4,5]` / `World v1~5`；`SUPPORTED_SCENE_SCHEMA_VERSIONS=[1]` 零改 |
| `TC-F6-W-02` | 顶层判别 | 加载 F6 描述 / F4 描述 / 两者皆不符 | F6→`scene_graph_schema.js`+`scene_graph_wireframe.js`；F4→既有路径（零改）；非法→`ERR_SCHEMA_INVALID` 拒载 |
| `TC-F6-W-03` | F6 严格性 | 14 键闭合/禁浮点/规范化/`scene_graph_hash` 本地重算 | 与 `docs/83 §7.2 L1` 一致；`source_hash` 仅展示不校验（Web 不接触 World） |
| `TC-F6-W-04` | SVG DOM 线框 | 2D 四图元 + 3D `derived_meshes` 正交 XY 投影 | 整数 `BigInt`、边去重升序、首帧必呈现不白屏；与 CLI 同 `source_hash` 元素集合一致（AC-F6-26） |
| `TC-F6-W-05` | 防 XSS | 注入 `<script>` 的 `node_id`/JSON | `createElementNS`+属性白名单+`textContent`；无 `innerHTML`/`eval`；安全转义 |
| `TC-F6-W-06` | 只读边界 | 交互与依赖扫描 | 无写控件、无新画布、无 `CommandApi`、无新依赖、零网络外发；F4 单测回归 |

### 7.4 `AC-F6-01..30` ↔ 契约测试映射

| AC | 主题 | 用例 |
|---|---|---|
| AC-F6-01 | 版本矩阵 | `TC-F6-C-01/25`、`TC-F6-L-02` |
| AC-F6-02 | 6 节点准入与参数 | `TC-F6-L-01/03/04`、`TC-F6-C-02/03` |
| AC-F6-03 | `Shape2D` 最小集 | `TC-F6-L-03/04`、`TC-F6-C-04` |
| AC-F6-04 | `Mesh` 与资产外置 | `TC-F6-L-06/08`、`TC-F6-C-22` |
| AC-F6-05 | `Transform` 定点 TRS | `TC-F6-L-04`、`TC-F6-C-03/14` |
| AC-F6-06 | `Material` PBR | `TC-F6-L-04/08`、`TC-F6-C-03/22` |
| AC-F6-07 | `UV` 定点 | `TC-F6-L-04`、`TC-F6-C-03/14` |
| AC-F6-08 | `Extrude` 绑定与派生 | `TC-F6-L-07/10`、`TC-F6-C-05/23` |
| AC-F6-09 | `Box→Mesh` 派生 | `TC-F6-L-09`、`TC-F6-C-17` |
| AC-F6-10 | 浮点隔离 | `TC-F6-L-19`、`TC-F6-C-14`、3 门禁 |
| AC-F6-11 | 逻辑哈希与投影零改 | `TC-F6-L-15`、`TC-F6-C-26`、白名单门禁 |
| AC-F6-12 | `SceneGraphDescription` 与独立域 | `TC-F6-L-13/14/15`、`TC-F6-C-14` |
| AC-F6-13 | 描述符进状态、大资产外置 | `TC-F6-L-08`、`TC-F6-C-22`、体积断言 |
| AC-F6-14 | 绑定不变量与确定性 | `TC-F6-L-07`、`TC-F6-C-08/20` |
| AC-F6-15 | F4 零漂移 | `TC-F6-C-26`、`git diff --exit-code engine/vibeloom-observe` |
| AC-F6-16 | 只读零写与退出码 | `TC-F6-C-20/24`、`TC-F6-L-20` |
| AC-F6-17 | 3 静态门禁 | 3 门禁 + `TC-F6-L-16/19` |
| AC-F6-18 | 路径守卫、原子写、预算 | `TC-F6-C-10/11/12/21` |
| AC-F6-19 | Web 最小扩展与只读 | `TC-F6-W-01/02/06` |
| AC-F6-20 | 防 XSS 与无白屏 | `TC-F6-W-04/05` |
| AC-F6-21 | 新黄金值 `GH-F6-00..05` | `TC-F6-C-29`、`gen_gh_f6.py` |
| AC-F6-22 | 旧黄金值/verify 零漂移 | `TC-F6-C-26/27`、`release_smoke.sh` |
| AC-F6-23 | 静态门禁与测试回归 | 全量 `cargo test` + 3 门禁 + `01~09` |
| AC-F6-24 | `verify f6-scene-geometry` | §7.5、`TC-F6-C-27` |
| AC-F6-25 | 注入缺陷门禁 | §7.7、`TC-F6-C-28` |
| AC-F6-26 | 确定性与跨入口同源 | `TC-F6-C-08`、`TC-F6-W-04` |
| AC-F6-27 | 负向安全样例 | `TC-F6-C-10/11/22`、`TC-F6-W-05` |
| AC-F6-28 | 范围 + 验收证据 | §7.4 全项 + `git diff --stat` |
| AC-F6-29 | 旧回归 + 文档与发布说明 | `TC-F6-C-26/27` + `docs/81~88` |
| AC-F6-30 | 目标值口径裁定 | 不以未实测性能数值判通过/失败 |

### 7.5 `verify --scenario f6-scene-geometry` 步骤与校验点

自包含临时目录（不读写 `--world`），成功 `succeed("REPLAY_MATCH", data, pretty)` / exit 0；`data` 含 `scenario/passed/expected/actual/gh_f6_00..05/baseline`。

| 步 | 行为 | 校验点 |
|---|---|---|
| 1 | `tmp` 执行 `docs/82 §11.1` / `docs/83 §10.2` 冻结构建序列（`init v5 --seed 0` → 2 `asset import` → 7 `node add` → 1 `link` → `step 1`） | 空 hash == `GH-F6-00`；step 后逻辑 hash == `GH-F6-01` |
| 2 | `project_scene_graph` / `scene_graph_json` | `scene_graph_hash == GH-F6-02`；两次字节相同；14 键/无浮点/无排除项；`nodes` 6 项覆盖 6 类描述符节点 |
| 3 | `scene_meshes(None)` / `(Some(n3))` / `(Some(n5))` + `--out` | `Box→Mesh` 派生 hash == `GH-F6-03`；`Extrude` 派生 hash == `GH-F6-04`；`Some` 仅 1 项；`--out` 文件字节 hash == `GH-F6-05` |
| 4 | 零写断言 | 步骤 2~3 前后 R1~R8 + 7 项基线向量逐项不变 |
| 5 | 负例矩阵（§7.2 `TC-F6-C-01..24` 对应 14 类，全部零副作用） | `init 6` / v4 提交 F6 / 参数越界 / `n=4097` / `Extrude` 绑定错与成环 / `bevel>=depth` / blob 缺失与篡改 / `--node` 不存在或非可派生 / 路径越界 / 写失败注入 / >8 MiB / 混入浮点或时间戳 |
| 6 | 清理 `tmp` | 目录已删除；无残留 |

### 7.6 `scripts/gen_gh_f6.py` 职责与输出格式（**不写任何具体 hex**）

- **职责**：Python 3 标准库（`hashlib`/`json`/`struct`）独立参考实现，**不读 Rust 产物、不预填黄金值**；按 `docs/83 §6.5`、`§5.4`、`docs/82 §11.1` 自算 `GH-F6-00..05`，与 Rust 实测**逐字符一致**后才允许回填 `tests/golden/gh_f6.json`（AC-F6-21）。
- **输出格式**：JSON 对象，键 `gh_f6_00..gh_f6_05`，值为 `"0x"+64 小写 hex`；`--check` 模式逐字符比对已回填 `gh_f6.json`，不一致即非零退出；**禁止输出/硬编码任何黄金 hex**。
- **硬断言**：`len(b"VIBELOOM_SCENE_GRAPH_V1")==23`、`hex()=="564942454c4f4f4d5f5343454e455f47524150485f5631"`；护栏与顶点/面表、固定键序与 Rust 单源同阈值（`docs/83 §8.1`）。

### 7.7 注入缺陷门禁（AC-F6-25）落为契约测试

| 注入 | 必失败门禁 / 用例 |
|---|---|
| ① `vibeloom-scene`/`contract::scene` 写 World 或改 `eval_mode` | `check_no_mut_world.sh` + `TC-F6-L-20` + `TC-F6-C-20` + verify 零写断言 |
| ② `scene_graph_hash` 混入 `render_hints`/布局/时间戳/绝对路径 | `check_projection_whitelist.sh`（12 字段 + 排除词）+ `TC-F6-L-14` + `GH-F6-02` + `D5` |
| ③ 逻辑层或投影出现浮点 token | `check_p2_determinism.sh`（`--exclude=float_view.rs`）+ `TC-F6-L-19` + `TC-F6-C-14` |
| ④ `float_view` 被 `hash.rs` 引用 | `check_p2_determinism.sh` 反向依赖检查 |
| ⑤ 修改 F4 `SceneDescription`/`scene_hash`/`VIBELOOM_SCENE_V1` 或 `GH-F4-*` 漂移 | `git diff --exit-code engine/vibeloom-observe` + `TC-F6-C-26` + `verify f4-readonly-preview` |
| ⑥ `scene describe --out` 未被路径守卫拒绝 | `TC-F6-C-10` + verify 负例 ⑪ |
| ⑦ v1~4 世界被静默迁移 | `TC-F6-C-01/25` + `GH-01/02/P3-00/F5-00` 复现 |
| ⑧ `Extrude` 绑定悬空/成环未被拒 | `TC-F6-L-07` + `TC-F6-C-05` + verify 负例 ⑤ |
| ⑨ 域串 hex 漏字符 | `gen_gh_f6.py` 域串断言 + `check_projection_whitelist.sh` 字面量计数 + `TC-F6-L-13` |
| ⑩ 默认 schema 版本变更未登记 | `release_smoke.sh` 版本/默认版本断言 + `TC-F6-C-01/25` + C-9/C-10/C-11 |

---

## 八、Web 壳加载契约（INV-F6-13、`docs/82 §10`）

### 8.1 顶层判别键分派（`A-F6-14`、`docs/83 §7.2 L1-9`）

Web 壳 `loader.js` 加载逻辑不变（本地 file + 同源只读 GET，`credentials:'omit'`、`redirect:'error'`、≤ `maxJsonBytes`）；`main.js` 解析后按顶层判别键分派：

| 条件 | 类型 | 校验链 | 渲染链 |
|---|---|---|---|
| 含 `scene_graph_hash` ∧ `scene_graph_schema_version`，且不含 `scene_hash`/`schema_version`/`render_items` | **F6 场景图描述** | 新增 `scene_graph_schema.js`（14 键闭合 + 禁浮点 + 规范化自检 + 本地重算 `scene_graph_hash`，复用 `hash.js::sha256`）；**不验 `source_hash==world.hash()`**（Web 不接触 World，`D-84-04`） | 新增 `scene_graph_wireframe.js`（SVG DOM 整数线框） |
| 含 `scene_hash` ∧ `schema_version` ∧ `render_items`，且不含 `scene_graph_hash`/`scene_graph_schema_version` | **F4 场景描述** | 既有 `scene/schema.js`（**零改动**） | 既有 `render/backend.js` + `render/svg.js`（**零改动**） |
| 两者皆不符 | 非法 | `ERR_SCHEMA_INVALID` 拒绝加载，保持上一有效画面或安全空态，不白屏 | — |

### 8.2 校验点与版本契约

- `world_schema_version ∈ {1,2,3,4,5}`（C-15；文案 `World v1~5`）；`format_version==1`、`scene_graph_schema_version==1`；`scene schema_version` 保持 1（F6 不升版）。
- `scene_graph_hash` 按 `SHA256(23B 域 ‖ 1:LeU32(4B) ‖ utf8(canonical_json(SceneGraphPreimage 12 字段)))` 本地重算比对（`FZ-83-03` 哈希字段为 `"0x"+64 小写` 字符串）；不符 → 拒绝加载、安全空态、不修复。
- L1~L5 严格性见 §4.5（重复键/浮点/键重排/缩进/CRLF 由规范化断言兜住；护栏超限拒绝渲染不 OOM）。

### 8.3 防 XSS 与只读边界

- **SVG 属性白名单**：仅 `createElementNS(SVG_NS, tag)` + 白名单属性（`viewBox,x1,y1,x2,y2,cx,cy,r,points,class,data-source-hash,data-scene-graph-hash,data-node-id,data-fixed-scale`）；禁 `innerHTML`/`eval`/`outerHTML`/`setAttribute('href',…)`；数值经 `BigInt` 整数校验后 `String()` 写入，文本用 `textContent`；`node_id`/hash 经形态白名单后方可写入 `data-*`。
- **整数正交 XY 投影**：`viewBox` 由图元/派生顶点 AABB 并集计算（`pad=max(1,span/10)`，整数截断；空场景 `"0 0 1000 1000"`），全程 `BigInt`；3D `derived_meshes` 取 `vertices[][0],vertices[][1]`、边去重升序；与 CLI 同 `source_hash` 下元素集合一致（AC-F6-26）。
- **只读边界**：无写控件、无新画布、无 `CommandApi` 调用、无新外部依赖、零网络外发；视图 pan/zoom/选中态外壳私有不进哈希；首帧必呈现 SVG DOM。

---

## 九、与既有 30 叶命令零语义漂移的兼容性

### 9.1 计数与参数不变（`docs/81 §8.2 C-9..C-16`）

| 计数项 | v0.5.0 | v0.6.0 | 说明 |
|---|---|---|---|
| crate | 10 | **11** | +`vibeloom-scene`（只读） |
| 节点类型 | 13（disc 0..12） | **19**（disc 0..18） | 只追加 6 类描述符节点 |
| CLI 叶命令 / 顶层组 | 30 / 20 | **32 / 21** | +`scene describe` / `scene mesh`（+1 顶层组） |
| verify 场景 | 5 | **6** | +`f6-scene-geometry` |
| 测试 / 文档 | 173 / 81 | **173+F6 / 81+F6** | 只追加 |

- 既有 30 叶命令（`init`/`node`/`link`/`unlink`/`graph`/`eval`/`step`/`query`/`hash`/`validate`/`events`/`audit`/`snapshot`/`replay`/`verify`/`frame`/`export`/`preview`/`asset`/`bundle` 等）**参数、返回体、退出码、语义零改动**；`output.rs`/`frame.rs::guard_out_path`/`write_export_file` 直接复用，零改一行。
- `query --kind` 不扩取值；`validate` 规则集零新增；`vloom preview`（F4 路径）与 `GH-F4-00~02` 逐字节不变；`scene schema_version` 保持 1。

### 9.2 已登记口径变更清单 C-9..C-16（承接 `docs/81 §8.2`、`docs/82 §13.3`、`docs/83 §9.1`，本文不新增）

| 编号 | 变更项 | v0.5.0 → v0.6.0 | 波及面（测试口径一次改完） |
|---|---|---|---|
| C-9 | `DEFAULT_SCHEMA_VERSION` | `4 → 5` | `contract/src/lib.rs`、`cli/main.rs`、`README.md`、`docs/61` |
| C-10 | `SCHEMA_VERSION_SUPPORTED` | `[1,2,3,4] → [1,2,3,4,5]` | `world.rs`（`[u32;4]→[u32;5]`）、`p3_schema.rs` |
| C-11 | **schema 负向边界** | **`5` 被拒 → `6` 被拒，`5` 合法** | `p3_schema.rs`、`p2_gates.rs`、qa04/qa05、`README.md` |
| C-12 | 节点类型计数 | 13 → 19 | `README.md`、`docs/61` |
| C-13 | CLI 命令计数 | 30 叶/20 组 → 32 叶/21 组 | `cli/main.rs`、`README.md`、`docs/61` |
| C-14 | verify/测试/文档计数 | 5/173/81 → 6/173+F6/81+F6 | `README.md`、`docs/00`、`docs/61` |
| C-15 | Web 支持集与文案 | `[1,2,3,4]`/`v1~4` → `[1,2,3,4,5]`/`v1~5` | `web/src/scene/constants.js`、Web 单测；`scene schema_version=1` |
| C-16 | 求值器 6 分支与派生 | 无 → 6 描述符分支 + 纯函数派生（不进哈希） | `evaluator.rs`、`vibeloom-scene` |

---

## 十、安全契约（接口视角）

| 威胁 | 载体 | 控制点（落点） | 失败行为 |
|---|---|---|---|
| 路径穿越 / 越界写 | `scene describe --out <world>/.vibeloom/world.bin` | 复用 `frame::guard_out_path`（词法 + `canonicalize` 双口径），先于求值/写盘（§3.4） | `ERR_PARAM_TYPE`/2，零写 |
| 半截产物 / 写失败 | `--out` 无权限/磁盘满/目录不存在 | `frame::write_export_file`（tmp+fsync+rename+读回，失败删 tmp，§3.4） | `PERSIST_FAIL`/1，无 `.tmp-*`、原文件不变 |
| 符号链接 / 非普通文件读劫持 | `assets/<hex>` 指向敏感文件 | 复用 `vibeloom_asset::store::read_blob`（`symlink_metadata` 判非符号链接且普通文件） | `RESTORE_FAIL`/5 |
| 资产摘要篡改 / 引用断裂 | 手工构造 `h0..h3`/`len` 或改 blob | `sha256_from_h` 重建 + `read_blob` 重算 sha256/len/format | `HASH_MISMATCH`/6 + `data.failed`，不修复 |
| 场景图绑定悬空/类型错/成环 | `Extrude.contour` 绑非 `Shape2D` 等 | 内核 `txn::would_cycle` + `binding.rs` 类型判定（§7.1 `TC-F6-L-07`） | `ERR_PARAM_TYPE`/`ERR_NODE_NOT_FOUND`/`ERR_CYCLE_DETECTED` |
| 派生溢出 / 内存炸弹 | 超大 `polyline.n`/`depth`/坐标 | `i128`+`checked_*` + §5.3 护栏（预检先于分配） | `BUDGET_EXCEEDED`/`EVAL_ERROR` |
| 非确定性 / 浮点回写 | `float_view` 或壁钟混入投影/哈希 | 禁浮点（`--exclude=float_view.rs`）+ 反向依赖门禁 + 7 项基线 | `NON_DETERMINISTIC_CLOCK_READ`/`MODULE_REJECTED`（门禁） |
| 篡改场景图描述 | 改 `scene_graph_hash`/字段/键序/浮点 | canonical 规范化 + `scene_graph_hash` 重算（CLI/Web 双端，§4.5） | `ERR_SCHEMA_INVALID`/`HASH_MISMATCH` |
| Web XSS / 白屏 | 注入 `<script>` 的 `node_id`/JSON | `createElementNS` + 属性白名单 + 形态校验 + `textContent` + 顶层错误边界（§8.3） | 安全转义，保持上一有效画面或安全空态 |
| 信息泄漏 | 错误信息回显路径/环境 | `A-84-07`：`out` 仅回显用户传入路径；`error` 不含绝对路径/环境变量/主机名；产物零路径零主机 | — |
| 域混用 | `VIBELOOM_SCENE_GRAPH_V1` 误用 F4/F5 域 | 23B 长度与 hex 硬断言 + 七域互斥单测 + 投影白名单计数 | `HASH_MISMATCH`/门禁 |

**安全视角结论**：F6 **无登录、无账号、无权限系统、无密钥、无凭据、无网络**；攻击面 =「本地文件只读 + `--out` 外部文件写 + 哈希完整性 + Web 只读 DOM 渲染」，全部控制点在上述 11 行闭环。须进入严格模式复核：① `SceneApi` 只读零写与 `guard_out_path`/原子写复用（§2.3/§3.4）；② 失败形状唯一与信息不泄漏（`A-84-04`/`A-84-07`）；③ Web 顶层判别与防 XSS（§八）。

---

## 十一、与 `docs/81/82/83` 的一致性检查表 + 未决/假设清单

### 11.1 一致性检查表

| 核对面 | `docs/81` | `docs/82` | `docs/83` | 本文 `docs/84` | 结论 |
|---|---|---|---|---|---|
| `SceneApi` 3 方法全 `&self` | FR-F6-11/12 | §8.1 | §2.1/§2.2 | §2.1 | 一致 |
| 只产 DTO/字节、不写盘、`--out` 归 CLI | INV-F6-08 | §8.1 | §2.1/§2.3 | §2.1/§2.3 | 一致 |
| `scene describe`/`mesh` 参数与 `SCENE_OK` | §四 | §8.2/§8.3 | §3.4 | §3.2/§3.3 | 一致 |
| `DescribeData` 8 键 / `MeshData` 4 键 | §四 | §8.3 | §2.1 | §2.2/§3.2/§3.3 | 一致 |
| 路径守卫 + 原子写复用 `frame.rs` | INV-F6-11 | §8.4 | §2.3 | §3.4 | 一致 |
| 顶层 14 键 + canonical + 末尾恰一个 LF | §3.2 | §7.1/§7.2 | §6.1/§6.2 | §4.3/§4.5 | 一致 |
| `mesh_refs[]` 键数 | — | §7.3（标题 10） | §6.3（标题 10）/Schema（9） | **9 键**（`D-84-01`） | 显式裁决 |
| 嵌套对象键序 = UTF-8 字节序 | — | §5.2/§7.3（文本序） | `FZ-83-01` | `D-84-02`/§4.6 | 显式裁决 |
| 域串 `23B`/`5649…5631` | §3.2 | §3.3 | §6.6 | §7.1 `TC-F6-L-13` | 一致（Python 核算） |
| 错误码/exit/`FZ-83-06` | §5.1 | §8.3/§11.3 | §7.1/§7.3 | §5.1/§5.2 | 一致 |
| `FZ-83-01..08` 逐条落条款 | — | — | §1.2 | §4.6 | 全覆盖 |
| EX-F6-01..14 / AC-F6-01..30 | §6/§7 | §11.6 | §7/§10 | §5.1/§7.4 | 全映射 |
| 只读 7 项基线向量 / 确定性 | §7.5 | §8.5 | §10.1 | §六 | 一致 |
| verify / `gen_gh_f6.py` / 注入门禁 | §8.1/§7 | §11 | §10.2/§10.3 | §7.5/§7.6/§7.7 | 一致，禁预填 |
| Web 顶层判别 / 防 XSS / 只读 | FR-F6-13 | §10 | §7.2 L1-9 | §八 | 一致 |
| C-9..C-16 / 32 叶 21 组 | §8.2 | §13.3 | §9.1 | §九 | 一致 |

### 11.2 未决 / 假设清单（**不阻塞施工**）

| 编号 | 项 | 本阶段默认处理 | 需确认方 |
|---|---|---|---|
| Q-84-01 | `SceneGraphDescription` / `DerivedMesh` 的 JSON Schema 是否单独落盘为机器可校验文件 | 沿用 `docs/83 §11` 内联两份 Schema（文档化 + 生成期自检）；运行期权威判据为 L1~L5（`FZ-83-08`），不额外增文件 | 主理人 + 后端 |
| Q-84-02 | `HASH_MISMATCH` 之外是否对 `ERR_PARAM_TYPE` 提供字段级定位 `data` | 默认不提供（极简形状，`A-84-04`；错误码 + 文案已足够 Agent 决策），避免第二判据源 | 主理人 |
| Q-84-03 | Web 是否在元信息区展示 `source_hash` | 默认仅展示不校验（Web 不接触 World，`D-84-04`），F4 徽章口径零改 | 主理人 + 前端 |
| Q-84-04 | `scene mesh` 有 `--node` 且该节点无可派生项时返回空列表还是报错 | 默认 `SCENE_OK` + `mesh_count=0`、`meshes:[]`（`A-84-09`、`TC-F6-C-19`），与空世界语义一致 | 主理人 |

---

## 十二、检查清单

- [x] `SceneApi` 3 方法逐签名/语义/返回 DTO/只读保证/与 7 个既有 trait 关系 → §二
- [x] `vloom scene` 2 子命令完整契约（参数/默认值/约束/`data` 键序/`SCENE_OK`/失败/exit/stdout-stderr/路径守卫/原子写/`--pretty`/`--node` 有无） → §三
- [x] 输入输出 JSON 契约（14 键与 `DerivedMesh` 示例、成功/失败体、占位哈希标注「示意非黄金值」、L1~L5 解析严格性） → §四
- [x] 参数/边界/错误映射总表（EX-F6-01..14、`docs/81 §5.1` 全量、是否带 `data`、`FZ-83-01..08` 逐条落条款） → §五、§4.6
- [x] 只读与确定性断言清单（R1~R8、D1~D10） → §六
- [x] 契约测试矩阵（库 20 + CLI 30 + Web 6 = 56 条、AC-F6-01..30 映射、verify 步骤、`gen_gh_f6.py` 职责、10 类注入门禁） → §七
- [x] Web 壳加载契约（判别键分派/版本与哈希校验/防 XSS/只读） → §八
- [x] 与既有 30 叶命令零漂移兼容性（32 叶/21 组、C-9..C-16） → §九
- [x] 安全契约（路径守卫/禁浮点布局渲染提示进哈希/SVG 白名单/信息不泄漏/无网络） → §十
- [x] 与 `docs/81/82/83` 一致性检查表 + 4 条显式裁决 + 未决/假设清单；不写业务代码；单一文件交付 → §一、§十一

---

_产出：架构师 高见远 · 基线 v0.5.0 · 面向 `0.6.0`（F6）· 仅接口契约与 CLI 规格，不含业务代码 · 汇报对象：交付总监 齐活林。_
