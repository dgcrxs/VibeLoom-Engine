# VibeLoom / 织界 · F4 接口契约与 CLI（只读渲染观察者与实时预览）

> 文档编号：66 ｜ 版本：v0.4.0-F4 ｜ 阶段：Phase 4 接口设计（F4 契约面与命令行） ｜ 产出角色：架构师 高见远
> 依据 Skill：`api.openapi_spec_generator` / `api.endpoint_contract_design`（映射为 Rust trait + CLI 子命令契约）/ `architecture.api_standard`（返回体与错误码规范）
> 执行模式：**严格模式（strict）**（命中硬规则 5：只读观察者 / 哈希域 / 路径守卫 / 三级降级 / 无 GPU 验证）
> 上游输入：`docs/62`（§3.1 CLI preview 契约、§3.2 场景描述 JSON、§5.1 错误码、§六 EX-F4-01..12、§七 AC、§八回归）、`docs/63`（P-01~P-05、状态矩阵、F4-DR-05/06）、`docs/64`（`vibeloom-observe` crate、`ObserveApi`、`VIBELOOM_SCENE_V1`、`fixed_scale=1000`、护栏、同源算法、无 GPU 验证）、`docs/65`（39 字段槽、`SceneProjection` 1..10、`FV-F4-01..14`、7 项护栏、禁预填 hex）、`docs/54`（P3 接口契约风格）、实际代码（`vibeloom-contract/src/{lib,frame,query,validation}.rs`、`cli/vloom/src/{main,output}.rs`、`cli/vloom/src/commands/frame.rs`、`engine/vibeloom-world/src/error.rs`）
> 权威声明：本文是 F4 切片 **契约面 trait、CLI 命令行、JSON 输入/输出、Web 同源加载、只读/确定性断言、测试用例** 的接口唯一裁决依据；与 `docs/62`/`docs/64`/`docs/65` 完全一致，不改需求语义与架构/数据裁决。
> 沿用铁律：`VlimoError` 判别式表零变化（disc 0..15、17；16 永不复用）；**零新增 `VlimoError` 判别式/节点类型/事件/命令类型**；`DOMAIN_SEP`/逻辑哈希公式/`LogicalStateProjection` 6 字段/postcard 口径零改动；逻辑层禁浮点；既有 22 条命令语义、`frame`/`export` 口径零改动；`EvalMode::Render` 保持未使用；黄金值禁预填（示例哈希一律标注「示意，非黄金值」）。

---

## 一、结论

- **当前判断**：F4 的契约增量 = **1 条只读 trait 方法**（`ObserveApi::project_scene`）+ **1 条只读 CLI 子命令**（`preview`，22→23）+ **1 个成功码**（`PREVIEW_OK`，非枚举成员）+ **1 份跨入口同源 JSON 契约**（11 顶层键 / 39 字段槽，见 docs/65）。错误码**全部复用既有码**，`{ok,code,data,error}` 返回体与退出码表**结构不变**。Web 壳不引入任何 HTTP 业务 API：它只做**同源只读 GET** 加载场景描述 JSON，不写状态、不提交命令、不接触 World 文件。
- **推荐动作**：① `ObserveApi` 归 `vibeloom-contract::observe`，全 `&self`，单一实现委托 `vibeloom-observe::project_scene`；② `preview` 沿用既有 `output.rs` 返回体与 `frame.rs` 的 `guard_out_path`/`write_export_file` 原子写；③ Web 加载契约以 `format_version`/`schema_version`/`source_hash`/`scene_hash`/护栏/整数校验为**加载前门禁**；④ 用 §六 只读断言 + §七 测试用例把「零写状态、确定性同源、三级降级」变成可检查项。
- **是否阻塞下一步**：否。trait 签名、参数约束、返回体、错误码、加载校验、断言与用例一次写死，后端/前端可照图施工。
- **最大风险**：① 把 `--at` 与 `--compositor` 的约束组合、或 `scene-out`/`svg-out` 双产物原子性做错 → 半截产物 / `ERR_PARAM_TYPE` 漂移；② Web 壳把 `source_hash` 只当展示而漏校验，导致篡改场景被加载 → `HASH_MISMATCH`；③ 把 `render_settings`/布局字段混进契约返回体或哈希 → `MODULE_REJECTED`；④ 误以为 Web 壳有退出码或写接口 → 破坏只读铁律。

---

## 二、`ObserveApi` 契约面定义

### 2.1 Trait 签名（`vibeloom-contract/src/observe.rs`，1 方法，全 `&self`）

```rust
/// 只读场景观察者（全 &self；不 persist / record_event / recompute_hash /
/// eval_edit / tick_once / budget.check；不读壁钟；不启用 EvalMode::Render）
pub trait ObserveApi {
    /// 从 &World 纯函数投影场景描述。
    /// compositor=None → frame_summary 空真；t_ms=None → frame_summary.t = t0。
    /// 单一实现委托 vibeloom_observe::project_scene。
    fn project_scene(
        &self,
        compositor: Option<&NodeId>,
        t_ms: Option<i64>,
    ) -> Result<SceneDescription, VlimoError>;
}

impl ObserveApi for Contract {
    fn project_scene(&self, compositor: Option<&NodeId>, t_ms: Option<i64>)
        -> Result<SceneDescription, VlimoError> {
        vibeloom_observe::project_scene(&self.world, compositor, t_ms)
    }
}

/// 唯一 JSON 序列化入口（自由函数，非 trait 方法）：
/// 字段声明序 = docs/62 §3.2 / docs/65 §3.1 固定键序；紧凑单行 + 末尾恰一个 LF；不受 --pretty 影响。
pub fn scene_json(scene: &SceneDescription) -> Result<String, VlimoError>;
```

> **方法数 = 1**（`project_scene`）。`scene_json` 与 `vibeloom_observe::svg::scene_svg` 是自由函数，不进契约面 trait（与 `export_json` 同款，A-52-07 / A-64-02）。

### 2.2 只读保证（逐条可判定）

| 保证 | 落点 | 检查手段 |
|---|---|---|
| 签名 `&self`，零 `&mut World` / `mem::replace` | trait + impl + 领域 crate | `check_no_mut_world.sh`（TARGETS 含 `observe.rs` + `observe/src`） |
| 不 `persist`/`record_event`/`recompute_hash`/`eval_edit`/`tick_once`/`budget.check` | 全链无调用 | 类型系统 + grep + 7 项基线向量 |
| 只看已应用 `world.nodes/edges`，忽略 `pending_commands` | 投影入口 | 单测（pending 不计入渲染项/相机/关键帧） |
| 不读壁钟/随机；禁浮点/禁 HashMap/HashSet | 领域 crate 三铁律 | `check_p2_determinism.sh` |
| `EvalMode::Render` 零使用；`RenderFrame` 零改动 | docs/64 §4.4 | `git diff --exit-code render.rs` |
| 不产生任何业务写接口 | Web 壳全 `web/` | `grep -rn "CommandApi\|world.bin\|events.log\|persist\|record_event" web/` 空 |

### 2.3 与 `QueryApi` / `FrameApi` / `ValidationApi` 的关系

| 面 | 关系 | 边界 |
|---|---|---|
| `QueryApi`（`state/result/hash/graph/node_list/events/audit`） | **并列只读 trait**；`ObserveApi` 不往 `QueryApi` 塞新 `--kind` 取值（X3-13 / docs/54 §4.5） | `query --kind` 零改动；`node_list` 不新增描述层字段 |
| `FrameApi`（`frame_at`/`export_sequence`） | **数据共享、职责不替代**：`ObserveApi` 的 `frame_summary` 复用 `vibeloom_video::frame::{frame_at, export_sequence, seq_hash}` **同一实现源**，保证 `frame_summary.frame_hash` 与 `frame`/`export` 逐位一致（`GH-F4-01 == GH-P3-02`，AC-F4-04） | `frame`/`export` 两条命令语义零改动；`frame_summary` 是**只读摘要**，不返回像素 |
| `ValidationApi`（`validate`，规则集 V01/P2/P3 共 11 条） | **无调用关系**：`preview` 不触发 `validate`（沿用 docs/52 「frame/export 不得 validate」禁令）；`ObserveApi` 不扩展规则集 | `validate` 纯函数、不写事件；F4 零新增规则 |
| `CommandApi` / `SnapshotApi` | 无调用关系；`preview` 不入队、不消费预算、不建快照 | 命令预算 `256/10000` 不变 |

### 2.4 契约面变更汇总（给后端）

| 文件 | 变更 |
|---|---|
| `engine/vibeloom-contract/src/observe.rs`（新） | `ObserveApi` + `impl for Contract` + `scene_json` + 序列化结构（`SceneFile` 等，字段声明序=固定键序） |
| `engine/vibeloom-contract/src/lib.rs` | `pub mod observe;` + 重导出 `ObserveApi`/`scene_json`/`SceneDescription` |
| `engine/vibeloom-observe/*` | 领域投影 / 哈希 / units / guards / svg（见 docs/64 §5.1、docs/65 §2.1） |
| `cli/vloom/src/commands/preview.rs`（新） | `preview_cmd` / 路径守卫复用 / 原子写 / 双产物提交 |
| `cli/vloom/src/main.rs` | `Cmd::Preview { compositor, at, scene_out, svg_out }`；`#[command(version = "0.4.0")]` |
| `cli/vloom/src/commands/verify.rs` | `--scenario f4-readonly-preview` + `GH_F4_*` 常量（**禁预填**） |
| 其余契约面 / 22 命令 | **零改动** |

---

## 三、`vloom preview` 完整 CLI 契约

### 3.1 参数表（唯一权威）

| 参数 | 形态 | 必填 | 默认值 | 约束 | 说明 |
|---|---|---|---|---|---|
| `--world <DIR>` | 全局参数（`global = true`） | 是（解析到有效 World 根目录即可） | `.` | 非空；沿用既有全局参数，不新增局部 `--world` | docs/62 标「必填」指必须指向有效 World 根目录；实现沿用既有 `default_value="."` |
| `--compositor <id>` | 子命令参数 | 否 | 无 | 存在且为 `Compositor`；绑定有效 | 不传 → `frame_summary: null`（空真） |
| `--at <t_ms>` | 子命令参数 | 否 | 无（未传时 `frame_summary.t = t0`） | `t ≥ 0` 且 i64 范围；**必须同时传 `--compositor`** | 违反组合 → `ERR_PARAM_TYPE` |
| `--scene-out <file>` | 子命令参数 | 否 | 无 | 非空；路径守卫拒 `<world>/.vibeloom/` | 写场景描述 JSON（紧凑单行 + 末尾 LF） |
| `--svg-out <file>` | 子命令参数 | 否 | 无 | 同上 | 写确定性 SVG 线框 |
| `--json` / `--pretty` | 全局参数 | 否 | `--json` | 沿用既有 | `--pretty` **只影响 stdout 展示，不影响 `--scene-out`/`--svg-out` 字节** |

> 约束组合（docs/62 §3.1、EX-F4-08）：`--at` 有值而 `--compositor` 缺失 → `ERR_PARAM_TYPE`/2；`--compositor` 单独给出 → 合法（`frame_summary.t=t0`）；两者都不给 → 合法（五要素中 `frame_summary:null`，仍产出 `render_items`/`camera`/`keyframes`）。

### 3.2 检查次序（唯一，防「先写后错」）

① clap 参数解析 → ② **双产物路径守卫**（`--scene-out`/`--svg-out` 均先于任何求值/落盘）→ ③ 约束组合校验（`--at`↔`--compositor`）→ ④ 打开 Contract（**只读**，不 persist）→ ⑤ `project_scene`（节点存在 → 类型 → `t≥0` → 绑定 → 姿态/溢出 → 护栏）→ ⑥ `scene_json` + `scene_svg` → ⑦ 双产物原子写 + 读回校验 → ⑧ 输出 `PREVIEW_OK`。

### 3.3 返回体（复用 `output.rs`，`{ok,code,data,error}`）

**成功（`PREVIEW_OK`，exit 0）** — 哈希为占位符，**示意，非黄金值**：

```jsonc
{ "ok": true, "code": "PREVIEW_OK", "data": {
    "schema_version": 1, "world_schema_version": 3,
    "source_hash": "0x…", "scene_hash": "0x…",      // 示意，非黄金值；禁预填 GH-F4-*
    "scene": { /* 见 §四.1 的 11 键场景描述对象 */ },
    "scene_out": "/tmp/f.json", "svg_out": "/tmp/f.svg",   // 仅实际给出时保留
    "backend": "static-svg-fallback"
  }, "error": null }
```

**失败（`fail_error`，exit 见 §3.4）**：

```jsonc
{ "ok": false, "code": "ERR_PARAM_TYPE", "data": null, "error": "ERR_PARAM_TYPE" }
```

- `data` 字段类型：`schema_version`/`world_schema_version` 为整数；`source_hash`/`scene_hash` 为 `"0x"+64hex`；`scene` 为 §四.1 对象；`scene_out`/`svg_out` 为字符串（仅传出参时存在）；`backend` 固定字面量 `"static-svg-fallback"`。
- stdout 的 `data` 键序沿用 `serde_json` 字典序（既有行为，A-54-06）；`data.scene` 内部键序由 `scene_json` 固定（§四.3），两者不冲突。

### 3.4 退出码与 stdout/stderr 分工

| 通道 | 成功 | 失败 |
|---|---|---|
| stdout | 结构化 JSON（`succeed` → `print_json`） | 结构化 JSON（`fail_error`/`fail_data` → `print_json`） |
| stderr | 空 | `fail_error` 额外 `eprintln!("{code}")`（既有 `output.rs` 行为）；clap 解析错误走 clap 默认（stderr，exit 2，非 JSON 包装） |

退出码语义沿用 `docs/26 §3.4`：0=成功；1=通用；2=用法/schema；3=预算；4=验证；5=状态未变更；6=确定性门禁失败。

### 3.5 原子写与路径守卫（双产物一次提交）

- **路径守卫**（复用 `frame.rs::guard_out_path`）：① 空路径 → `ERR_PARAM_TYPE`；② 词法归一 + 符号链接 `canonicalize` 双口径，规范化后位于 `<world>/.vibeloom/` 之下 → `ERR_PARAM_TYPE`；③ 对两个产物**都先守卫**，先于求值。
- **原子写**（复用 `frame.rs::write_export_file` 要素）：临时文件 `<out>.tmp-<pid>` → `write_all` → `sync_all` → 原子 `rename` → 读回比对；失败 → 删临时文件 → `PERSIST_FAIL`，目标文件保持原样。
- **双产物一致性**：视为一次提交——先全部路径守卫、再求值、再**全部临时文件 fsync 成功后统一 rename + 读回**；任一失败清理本次全部临时文件，并撤销本次已 rename 的产物（本次新建目标直接删除；覆盖既有目标以 rename 前备份恢复），保证「无半截产物、无 `.tmp` 残留、原状态不变」（EX-F4-11）。
- **失败即零副作用**：任一错误路径 `world.bin`/`events.log` 字节不变、7 项基线向量不变、不消费预算、不建快照。
- **不写 World 目录**：不得写 `<world>/.vibeloom/`、`world.bin`、`events.log`、`snapshots/`；世界目录内其它位置（如 `<world>/f.json`）允许（A-54-03 同款）。

---

## 四、JSON 契约

### 4.1 场景描述输出结构（11 顶层键；哈希占位，**示意，非黄金值**）

> 以下对象即 `data.scene` 与 `--scene-out` 文件内容。所有 `"0x…"` 为**占位符（示意，非黄金值）**，禁止预填 `GH-F4-*` 真实 hex；完整 39 字段槽逐字段定义见 docs/65 §三。

```jsonc
{
  "format_version": 1,
  "schema_version": 1,
  "world_schema_version": 3,
  "source_hash": "0x…",                 // 示意，非黄金值；= world.hash()
  "scene_hash": "0x…",                  // 示意，非黄金值；VIBELOOM_SCENE_V1 独立域
  "units": { "length": "mm", "time": "ms", "fixed_scale": 1000 },
  "render_items": [
    { "node_id": "n1", "kind": "box", "aabb": [0, 0, 0, 1000, 1000, 200] }
  ],
  "camera": { "node_id": "n4", "eye": [2000, 500, 1200], "target": [500, 500, 200],
              "far": 4000, "half_span": 3000, "axis": 0 },
  "keyframes": [
    { "node_id": "n5", "t": 0, "eye": [2000, 500, 1200], "target": [500, 500, 200] },
    { "node_id": "n6", "t": 200, "eye": [2000, 2400, 1200], "target": [500, 2400, 200] }
  ],
  "frame_summary": {
    "compositor": "n7", "width": 640, "height": 360, "frames": 3, "t0": 0, "dt": 100,
    "t": 0, "visible": ["n1"], "frame_hash": "0x…", "seq_hash": "0x…"   // 示意，非黄金值
  },
  "render_settings": { "backend_hint": "auto", "background": [0, 0, 0] }
}
```

- 空真语义（docs/65 §4.2）：`camera:null`、`keyframes:[]`、`frame_summary:null`、`visible:[]`、`render_items:[]`、`render_settings` 缺省均为**合法空真**，非错误；空场景仍 `PREVIEW_OK`/0 + 确定性空画面（EX-F4-12）。

### 4.2 Web 壳加载契约与校验清单（加载前门禁）

> 来源：文件选择或同源只读 GET（§五.1）。Web 壳**不接触 World 文件**、不写状态、不提交命令。校验任一失败 → 拒绝加载、P-05 提示、保持上一有效画面或安全空态，**不崩溃**。

| # | 校验项 | 判据 | 失败 code / 呈现 |
|---|---|---|---|
| 1 | JSON 可解析 | `JSON.parse` 成功；拒绝 DTD/外部实体（不用 DOMParser 解析 XML） | `ERR_SCHEMA_INVALID` / P-05 |
| 2 | 顶层键集合闭合 | 恰好 11 键，缺/多任一 → 拒；`render_settings` 可缺省 | `ERR_SCHEMA_INVALID` |
| 3 | `format_version` | `== 1` | `ERR_SCHEMA_INVALID` |
| 4 | `schema_version`（场景描述） | 在支持集（从 1 起只追加）；不支持 → 拒 | `ERR_SCHEMA_VERSION_UNSUPPORTED` |
| 5 | `world_schema_version` | `∈ {1,2,3}` | `ERR_SCHEMA_VERSION_UNSUPPORTED` |
| 6 | `source_hash` / `scene_hash` / `frame_hash` / `seq_hash` 形态 | 严格 `"0x"+64hex` 小写 | `ERR_SCHEMA_INVALID` |
| 7 | **源哈希与场景哈希自洽** | 以 §4.3 口径**重算 `scene_hash`**（`source_hash` 是 `SceneProjection #3`，被绑定）并与声明值比对；不符 → 拒（篡改 `source_hash` 亦在此暴露） | `HASH_MISMATCH` |
| 8 | 整数标量 | 全部 `Number.isSafeInteger` 或 BigInt 校验；拒浮点/科学计数法/NaN/Infinity | `ERR_SCHEMA_INVALID` |
| 9 | 容器排序键 | `render_items`/`visible` 按 `NodeId` 字节序升序；`keyframes` 按 `(t,NodeId)` 升序；不符 → 拒 | `ERR_SCHEMA_INVALID` |
| 10 | 护栏（docs/65 §七） | `render_items≤4096`、`keyframes≤256`、`camera≤256`、JSON≤1 MiB、`width/height≤4096`、`frames≤120`、`t≥0` | `BUDGET_EXCEEDED` |
| 11 | 反原型污染 | 白名单字段拷贝；`__proto__`/`constructor`/`prototype` 键一律拒 | `ERR_SCHEMA_INVALID` |
| 12 | `node_id` 白名单 | `[A-Za-z0-9_.:-]`，≤256 | `ERR_SCHEMA_INVALID` |
| 13 | 渲染项/可见项类型 | `kind` 仅 `"box"`（F4）；`camera.axis ∈ {0,1,2}` | `ERR_SCHEMA_INVALID` |
| 14 | 字节上限 | 响应体 ≤ 1 MiB | `BUDGET_EXCEEDED` |

> Web 壳**无退出码**：所有失败以 `code` + P-05 提示呈现（docs/62 §六）。`HASH_MISMATCH` 在 CLI `verify` 场景为 exit 6（§4.4）。

### 4.3 固定键序与编码（与 docs/65 §五一致）

- 顶层 11 键严格按 §4.1 声明序；嵌套对象按各自声明序；`render_items` 按 `NodeId` UTF-8 字节序、`keyframes` 按 `(t,NodeId)` 升序；`visible` 按字节序升序。
- 整数定长 LE（`LeU32`/`LeU64`/`LeI64`）；`CanonStr` = `LeU32` 长度 + UTF-8 裸字节；容器长度用 postcard varint；`Option` = 1B tag。
- `scene_hash = SHA256(b"VIBELOOM_SCENE_V1"(17B) ‖ scene.schema_version:LeU32(4B) ‖ postcard(SceneProjection 字段 1..10))`；**排除** `scene_hash` 自身、`render_settings`、一切布局/外壳私有字段（docs/65 §5.2、FV-F4-09/10）。
- JSON 序列化用 `#[derive(Serialize)]` 结构体字段声明序（**禁 `serde_json::Value`**），`serde_json::to_string` 紧凑单行 + 末尾恰一个 LF，不受 `--pretty` 影响；禁浮点/时间戳/绝对路径/主机名/随机（AC-F4-02/15）。

### 4.4 错误码映射表（全部复用既有码，零新增）

| 场景 | code | disc | exit | preview 运行时可达 |
|---|---|---|---|---|
| 场景描述 JSON 缺/多字段、类型错、非法 `--at`、路径守卫拒绝、非法场景描述 | `ERR_SCHEMA_INVALID` | 0 | 2 | ✅ |
| `--compositor` 节点不存在 | `ERR_NODE_NOT_FOUND` | 2 | 2 | ✅ |
| 目标非 `Compositor`、绑定无效、`--at < 0`、`--at` 无 `--compositor`、`--out` 空或落 `.vibeloom/` | `ERR_PARAM_TYPE` | 3 | 2 | ✅ |
| 渲染项数量/成本超护栏（超大场景、JSON>1 MiB） | `BUDGET_EXCEEDED` | 6 | 3 | ✅ |
| verify 断言失败 / 负例不符 | `VALIDATE_FAIL` | 8 | 4 | verify 场景 |
| 快照损坏、校验失败 | `RESTORE_FAIL` | 9〔注 A〕 | 5 | ✅（加载层） |
| 渲染前后 `world.bin` 字节不一致、黄金值不一致、`scene_hash` 重算不符 | `HASH_MISMATCH` | 10 | 6 | ✅（verify） |
| `--scene-out`/`--svg-out` 写盘失败 | `PERSIST_FAIL` | 12 | 1 | ✅ |
| 观察者私存状态 / `render_settings` 进逻辑投影（静态门禁） | `MODULE_REJECTED` | 13 | 1〔注 B〕 | 仅门禁 |
| 姿态退化（`P==T`）、i128/i64 收窄溢出 | `EVAL_ERROR` | 14 | 1 | ✅ |
| 检出壁钟读取 / 浮点混入逻辑层（静态门禁） | `NON_DETERMINISTIC_CLOCK_READ` | 15 | 1〔注 B〕 | 仅门禁 |
| World `schema_version ∉ {1,2,3}`、场景描述 `schema_version` 不支持 | `ERR_SCHEMA_VERSION_UNSUPPORTED` | 17 | 2 | ✅ |

- **成功码**：`PREVIEW_OK`（preview）、`REPLAY_MATCH`（verify）；`FRAME_OK`/`EXPORT_OK` 既有不变。
- **注 A（裁决 A-66-01）**：docs/62 §5.1 将 `RESTORE_FAIL` 的 disc 记为 `5`，但**已锁定的判别式表**（`error.rs`：`RestoreFail = 9`，docs/23/42）为 `9`；按「判别式只追加、不重排」铁律，本文取 **disc=9**，docs/62 §5.1 的 `5` 视为笔误（退出码 `5` 正确）。提请交付总监以**文档勘误**修正 docs/62，**不改代码**。
- **注 B（裁决 A-66-02）**：docs/62 §5.1 记 `MODULE_REJECTED`/`NON_DETERMINISTIC_CLOCK_READ` 退出码为 `1`，而现代码 `error.rs::exit_code()` 实际为 `2`/`6`。二者均为**静态门禁专用码**（不经 preview 运行时返回体），故不影响 preview 运行时契约；本文错误码表**以 docs/62 为准**（exit 1），F4 **不改 `error.rs`**（避免既有码语义漂移）。提请交付总监登记为后续独立维护项对齐，F4 不处理。

---

## 五、Web 壳与 CLI 的同源契约

### 5.1 同源只读 GET 协议（F4-DR-05 答复，docs/64 §8.4）

1. **来源**：仅 `http(s)://<当前 origin>/…`（`new URL(input).origin === location.origin`）的同源静态资源；或本地文件选择（`file://` 仅 File API，不发起 fetch）。
2. **方法**：仅 `fetch(url, { method:'GET', credentials:'omit', redirect:'error' })`；禁 POST/PUT/DELETE/PATCH、禁写请求头。
3. **协议白名单**：`http:`/`https:`/`file:`（File API）；禁 `data:`/`blob:` 执行、`javascript:`、跨站抓取。
4. **响应校验**：`Content-Type` 为 `application/json`（或本地静态服务 `text/plain` 兼容）；≤1 MiB；解析后走 §4.2 全量校验。
5. **无外发**：跨 origin 一律拒；不发往外部域名；不写任何源；CSP 限定 `connect-src 'self'`（docs/64 §8.3）。
6. **降级**：纯 `file://` 部署时 URL 输入不可用，仅保留文件选择（与 docs/63 §2.1 一致）。

### 5.2 `schema_version` / `source_hash` 校验

- **加载前**：`format_version==1`、场景 `schema_version` 在支持集、`world_schema_version∈{1,2,3}`（§4.2 #3~5）。
- **源哈希自洽**：Web 侧**重算 `scene_hash`**（因 `source_hash` 是 `SceneProjection #3`，篡改 `source_hash` 必致 `scene_hash` 不符）并与声明值比对 → 不符拒载（`HASH_MISMATCH`）。CLI `verify f4-readonly-preview` 额外断言 `source_hash == H1`（锁定投影瞬间的确切 World 状态，docs/65 §9.1）。
- **域隔离**：`scene_hash`/`source_hash`/`frame_hash`/`seq_hash` 四域互斥、不可比较；字段名互斥（docs/65 §六、INV-F4-08）。

### 5.3 `render_settings` 私有边界

- `render_settings`（`backend_hint`/`background`）是**外壳私有表现层**：可缺省（缺省用确定性默认值 `auto`/`[0,0,0]`），**不进 `scene_hash`、不进逻辑哈希、不回写 World**（EX-F4-04 / FV-F4-09）。
- Web 壳可本地修改视图态（pan/zoom/选中/当前后端/降级态），但**仅内存**，不进任何哈希、不落盘、不回写 JSON（FR-F4-10 / INV-F4-03）。
- 静态门禁：变更或省略 `backend_hint`/`background` → `scene_hash` 不变；`render_settings` 出现在逻辑投影 → `MODULE_REJECTED`（docs/65 §十自检 3）。

### 5.4 后端标识字段

| 字段 | 位置 | 取值 | 归属 |
|---|---|---|---|
| `data.backend` | CLI `preview` 返回体 | 固定字面量 `"static-svg-fallback"` | CLI 静态回退标识（docs/62 §3.1） |
| `render_settings.backend_hint` | 场景描述 JSON | 缺省 `"auto"` | 表现层提示，**非**实际后端 |
| 运行时后端标识 | Web 外壳私有内存态 | `'webgpu' \| 'webgl2' \| 'fallback'` | 展示于 P-02/P-04；**不进任何哈希、不落盘、不回写 JSON**（docs/65 §4.1） |

- 三级降级（INV-F4-05）：WebGPU 探测失败 → WebGL2 → 无 GPU 确定性 SVG 回退（与 CLI SVG 同源）；device lost → 降一档；任一档首帧呈现且**不白屏**；降级**不改** `scene_hash`/`source_hash`/渲染项/可见集合。

### 5.5 时间轴采样同源（docs/64 §6.5）

- CLI：`frame_summary` 复用 `vibeloom_video` 的 `frame_at`/`pose_at`；Web：`sampler.js` 用 BigInt 复刻 P3 §2.3 口径（`(t,NodeId)` 排序键、`div_euclid` 向 −∞、左右端夹取、逐坐标独立取整、`P==T` 退化保持上一有效帧）；禁止浮点插值/`Math.round`。

---

## 六、只读断言清单与确定性断言

### 6.1 只读断言（调用前后逐项不变）

对 `preview` / `ObserveApi::project_scene` / Web 加载，逐项比对 7 项基线向量 `B`（AC-F4-16 / docs/65 §二.2）：

| # | 项 | 不变判据 |
|---|---|---|
| 1 | `sha256(world.bin)` | 前后字节一致 |
| 2 | `hash` | `world.hash()` 前后相等 |
| 3 | `tick` | 不变 |
| 4 | `rng.state` | 不变 |
| 5 | `events.log` | 行数与内容均不变（不 `record_event`） |
| 6 | `pending` 条数 | 不变（不入队、不消费预算） |
| 7 | `eval_mode` | 不变（`EvalMode::Render` 零使用） |

补充断言：不 `persist`/`recompute_hash`/`eval_edit`/`tick_once`/`budget.check`；只看已应用节点；不读壁钟/随机；Web 壳全 `web/` 无写接口（§2.2 门禁）。

### 6.2 确定性断言

| # | 断言 | 判据 |
|---|---|---|
| 1 | 同 World 同参数两次 `preview`（不同输出路径） | 两个 `data.scene`、两个 `f.json`、两个 `f.svg` **分别逐字节相同**；`scene_hash`/`source_hash` 相等（AC-F4-03） |
| 2 | 两次独立进程 | 同上，逐字符一致（AC-F4-15 / FV-F4-12） |
| 3 | 键序/排序 | 顶层 11 键声明序、`render_items`/`visible` 字节序、`keyframes` `(t,NodeId)` 序（FV-F4-05/07/11） |
| 4 | 文本形态 | LF、末尾恰一个 LF、紧凑单行、无浮点/路径/时间戳/主机名/随机（AC-F4-02/15） |
| 5 | 同源同帧 | 同 `source_hash` + 同 `t`：CLI SVG 与 Web 三档的渲染项/姿态/可见集合一致（FV-F4-13） |
| 6 | 域隔离 | `scene_hash` 与另三域互不相等、不可互换（FV-F4-12） |
| 7 | 黄金值规程 | `GH-F4-*` 由 `scripts/gen_gh_f4.py` 独立自算 + 双端逐字符一致才回填；**本文与示例均不预填**（AC-F4-20） |

---

## 七、契约测试用例清单

> 预期 code / exit 按 §4.4；标记「示意」的哈希为占位符。所有失败用例须满足「失败即零副作用」（§3.5 / §6.1）。

### 7.1 正常用例

| ID | 场景 | 输入 | 预期 |
|---|---|---|---|
| TC-N-01 | 基线预览（无 out） | `preview --world <p3-timeline-video>` | `PREVIEW_OK`/0；`data.scene` 11 键齐全；`frame_summary` 按 `t0`；`backend="static-svg-fallback"` |
| TC-N-02 | 指定帧采样 | `preview --compositor n7 --at 100` | `PREVIEW_OK`/0；`frame_summary.frame_hash == GH-P3-02`（回填后）；`data.scene` 含 `n7` 摘要 |
| TC-N-03 | 双产物导出 | `preview --scene-out /tmp/f.json --svg-out /tmp/f.svg` | `PREVIEW_OK`/0；两文件确定性、读回一致；`data.scene` 与 `f.json` 逐字节等（AC-F4-01） |
| TC-N-04 | 无 compositor（空真） | 仅 `--world <含 Box 无 Compositor>` | `PREVIEW_OK`/0；`frame_summary:null`，仍产出 `render_items`/`camera`/`keyframes` |
| TC-N-05 | 空场景 | `--world <空 World>` | `PREVIEW_OK`/0；`render_items:[]`、`camera:null`、`keyframes:[]`、`frame_summary:null` |
| TC-N-06 | 旧世界只读 | sv=1/2 世界 | `PREVIEW_OK`/0；按 docs/65 §八兼容矩阵空真投影；旧 golden 需显式 `--schema-version` |
| TC-N-07 | Web 首帧 | 加载合法 `f.json` | 首帧呈现；P-02/P-03/P-04 可用；元信息哈希与 JSON 一致；无写接口（AC-F4-05/06） |

### 7.2 边界用例

| ID | 场景 | 输入 | 预期 |
|---|---|---|---|
| TC-B-01 | 边界 `t=0` | `--at 0` | `PREVIEW_OK`/0；左端夹取 |
| TC-B-02 | 右端夹取 | `--at 250`（>末帧 200） | `PREVIEW_OK`/0；姿态 == 末关键帧（P3 §6.2） |
| TC-B-03 | 护栏上界 | `render_items=4096`、`keyframes=256`、JSON=1 MiB | `PREVIEW_OK`/0（不超限） |
| TC-B-04 | 空真 `visible` | `--at 200`（无 Box 入视锥） | `PREVIEW_OK`/0；`visible:[]` 非异常 |
| TC-B-05 | `render_settings` 缺省 | scene 无 `render_settings` | `PREVIEW_OK`/0；用确定性默认值；`scene_hash` 与显式默认一致（FV-F4-09） |
| TC-B-06 | `--pretty` | `--pretty --scene-out f.json` | stdout 美化 JSON；`f.json` 仍紧凑单行 + LF（不受 `--pretty` 影响） |

### 7.3 异常用例

| ID | 场景 | 输入 | 预期 code / exit |
|---|---|---|---|
| TC-E-01 | `--at` 无 compositor | `--at 100` | `ERR_PARAM_TYPE` / 2；状态零变更 |
| TC-E-02 | `--at < 0` | `--at -1` | `ERR_PARAM_TYPE` / 2 |
| TC-E-03 | compositor 不存在 | `--compositor nX` | `ERR_NODE_NOT_FOUND` / 2 |
| TC-E-04 | 非 Compositor / 绑定无效 | `--compositor n1` 或相机绑定无效 | `ERR_PARAM_TYPE` / 2 |
| TC-E-05 | 姿态退化 / 溢出 | `P==T`、i128 收窄溢出 | `EVAL_ERROR` / 1 |
| TC-E-06 | 快照损坏 | `world.bin` 截断 | `RESTORE_FAIL` / 5（或 `ERR_SCHEMA_INVALID` / 2，按加载层口径） |
| TC-E-07 | World schema 越界 | `world.schema_version=4` | `ERR_SCHEMA_VERSION_UNSUPPORTED` / 2 |
| TC-E-08 | 场景描述版本越界 | scene `schema_version` 不支持 / `format_version≠1` | `ERR_SCHEMA_VERSION_UNSUPPORTED` / `ERR_SCHEMA_INVALID` / 2 |
| TC-E-09 | 非法场景描述 | 缺/多字段、类型错、浮点、键序异常 | `ERR_SCHEMA_INVALID` / 2；不落盘 |
| TC-E-10 | **源哈希不匹配** | 篡改 `f.json` 的 `source_hash`（或 `scene_hash`） | CLI verify：`HASH_MISMATCH` / 6；Web：拒载 + P-05（§4.2 #7） |
| TC-E-11 | 四域混用 | 以 `frame_hash` 冒充 `scene_hash` | `HASH_MISMATCH` / 6；Web 拒载 |
| TC-E-12 | 超大场景（CLI） | `render_items=4097` 或 JSON>1 MiB | `BUDGET_EXCEEDED` / 3；状态零变更、无半截文件 |
| TC-E-13 | 超大场景（Web） | 加载 >1 MiB JSON | `BUDGET_EXCEEDED`；拒渲染、不 OOM、保留上一有效画面 |
| TC-E-14 | 注入缺陷（门禁） | 观察者写 `world.tick`/混入 `render_settings`/浮点 | `MODULE_REJECTED`/`NON_DETERMINISTIC_CLOCK_READ`；`check_*` 脚本失败 |

### 7.4 路径守卫用例

| ID | 场景 | 输入 | 预期 |
|---|---|---|---|
| TC-G-01 | 空路径 | `--scene-out ""` | `ERR_PARAM_TYPE` / 2 |
| TC-G-02 | 写入 `.vibeloom/` | `--scene-out <world>/.vibeloom/f.json` | `ERR_PARAM_TYPE` / 2；零副作用 |
| TC-G-03 | `..` 归一后不命中禁区 | `--scene-out <world>/.vibeloom/../f.json` | 词法归一为 `<world>/f.json`，不命中 `.vibeloom` 守卫 → `PREVIEW_OK` / 0（世界目录内合法位置；真绕过需归一后仍命中禁区，如 `<world>/.vibeloom/sub/../f.json` → `ERR_PARAM_TYPE` / 2） |
| TC-G-04 | 符号链接绕过 | 父目录为指向 `.vibeloom` 的软链 | `canonicalize` 命中 → `ERR_PARAM_TYPE` / 2 |
| TC-G-05 | 父目录不存在 | `--scene-out /no/such/dir/f.json` | `PERSIST_FAIL` / 1；无 `.tmp` 残留 |
| TC-G-06 | 世界目录内合法位置 | `--scene-out <world>/f.json` | `PREVIEW_OK`/0（A-54-03） |
| TC-G-07 | 双产物部分失败 | 第一产物路径合法、第二落 `.vibeloom/` | 守卫先于求值 → `ERR_PARAM_TYPE` / 2；**两产物均未落盘** |

### 7.5 降级用例（Web 侧，无退出码）

| ID | 场景 | 模拟 | 预期 |
|---|---|---|---|
| TC-D-01 | 无 WebGPU | `navigator.gpu` 不可用 / adapter 失败 | 自动切 WebGL2；首帧呈现；后端标识更新；不白屏 |
| TC-D-02 | 双无 | `getContext('webgl2')` 为 null | 切无 GPU 确定性 SVG 回退；与 CLI SVG 同源；不白屏 |
| TC-D-03 | 设备丢失 | device lost / `webglcontextlost` | 降一档、保持确定性画面、提示；不写状态 |
| TC-D-04 | 降级不改哈希 | 降级前后比对 | `scene_hash`/`source_hash`/渲染项/可见集合一致（FV-F4-13） |
| TC-D-05 | 无 GPU 端到端 | headless Chromium + `--disable-gpu` + dump-dom | `<svg data-backend="fallback">` 存在、非白屏、元信息哈希与 JSON 一致（docs/64 §9.2；**当前未实际验证**） |

---

## 八、与既有 22 条命令零语义漂移的兼容性说明

| 维度 | 结论 | 依据 |
|---|---|---|
| 命令集 | 22 → **23 条**，只追加 `preview`；既有 22 条参数/输出/退出码零改动 | docs/62 §3.1、docs/65 §4.3 |
| `CommandKind`/`CommandPayload`/`CommandStatus` | 零改动；`preview` 只读、不入队、不新增命令类型 | docs/65 §4.3 |
| `EventType` / `events.log` | 零改动；不 `record_event` | §6.1 基线 #5 |
| `EvalMode` / `RenderFrame` | `EvalMode::Render=2` 保持未使用；`render.rs` 逐字节零改动、零实现、零使用 | docs/64 §4.4（A-64-01） |
| `VlimoError` 判别式 | 零新增（disc 0..15、17；16 永不复用）；成功码 `PREVIEW_OK` 非枚举成员 | §4.4、docs/65 §4.3 |
| `validate` / `query --kind` | 零新增规则、`--kind` 零新增取值 | §2.3、docs/54 §4.5 |
| `frame` / `export` | 不复用其命令行口径，仅复用底层 `vibeloom_video` 单一实现源；`frame_hash`/`seq_hash` 逐位一致 | §2.3（AC-F4-04） |
| 返回体 / 退出码 | `{ok,code,data,error}` 与退出码表结构不变；stdout/stderr 分工沿用 `output.rs` | §3.3/§3.4 |
| 旧世界 1/2/3 | 只读兼容；旧 golden 需显式 `--schema-version` 复现；无静默迁移 | docs/65 §八 |
| 工作区目录 | 不写 `<world>/.vibeloom/`、`world.bin` 等；产物仅写显式 `--out` | §3.5 |
| 黄金值 | 既有 `GH-01..`/`GH-P2-*`/`GH-P3-*` 零漂移；`GH-F4-*` 禁预填、双端一致才回填 | §6.2 #7、docs/65 §九 |

---

## 九、严格模式补充

### 9.1 风险清单与失败处理

| 风险 | 缓解 | 失败处理 |
|---|---|---|
| 双产物原子性被破坏（半截文件） | §3.5 两阶段提交 + 读回校验 | 任一失败清理临时文件/撤销本次产物，`PERSIST_FAIL`，阻断合入 |
| `source_hash` 漏校验致篡改场景加载 | §4.2 #7 强制重算 `scene_hash` | `HASH_MISMATCH` 拒载，保留上一有效画面 |
| `render_settings`/布局混入哈希 | §5.3 私有边界 + 投影白名单 | `MODULE_REJECTED`，`check_projection_whitelist.sh` 失败 |
| 错误码口径冲突（注 A/B） | §4.4 显式裁决 | 文档勘误/独立维护项，F4 不改代码 |
| Web 壳被扩写成编辑器 | 全 `web/` 无写接口门禁 | `grep` 命中即阻断（AC-F4-06） |
| 无 GPU 白屏 | 三级降级保底 + headless 验证 | AC-F4-07/18 失败即阻断 |

### 9.2 回滚与验收

- **回滚**：F4 全为只读新增（trait/子命令/契约/产物），`git revert` 不影响 v0.1~v0.3；判别式、投影、22 命令零改动。
- **验收**：§七用例全绿 + §六断言全通过 + `verify f4-readonly-preview`（`REPLAY_MATCH`/exit 0）+ 代码差异项（注 A/B）已登记；任一失败阻断发版（硬规则 5）。

### 9.3 日志与监控点（本地/CI，不作 F4 硬门禁）

`PREVIEW_OK` 次数与平均渲染项数；`ERR_PARAM_TYPE`/`BUDGET_EXCEEDED`/`HASH_MISMATCH`/`EVAL_ERROR`/`PERSIST_FAIL` 分布；Web 三档命中与降级次数；`verify f4-readonly-preview` 通过率；加载→首帧耗时（用于 docs/62 §7.6 目标值校准）。无外发。

### 9.4 验证命令（设计产出，当前**未实际验证**）

```bash
cargo build --release --locked
cargo test --workspace --locked
./target/release/vloom verify --scenario f4-readonly-preview
./target/release/vloom --world /tmp/f4 preview --compositor n7 --at 100 \
  --scene-out /tmp/f.json --svg-out /tmp/f.svg
bash scripts/check_no_mut_world.sh
bash scripts/check_p2_determinism.sh
bash scripts/check_projection_whitelist.sh
node web/serve.mjs --port 4173 &
chromium --headless --no-sandbox --disable-gpu --dump-dom \
  'http://127.0.0.1:4173/?scene=/tests/fixtures/p3-timeline-video.scene.json' > /tmp/f4.dom
grep -q 'data-backend="fallback"' /tmp/f4.dom && echo "GATE_PASS: 无 GPU 回退首帧非白屏"
node --test web/tests/e2e.mjs web/tests/sampler.test.mjs
```

> 上述命令均**未实际验证**（当前为接口设计阶段，开发实现后执行）。

---

## 十、裁决与待确认项

| 编号 | 项 | 本文取定 | 需确认方 / 影响 |
|---|---|---|---|
| **A-66-01** | docs/62 §5.1 `RESTORE_FAIL` disc 记为 5 | 取锁定判别式表 **disc=9**（docs/62 为笔误），exit 5 不变；建议文档勘误、不改代码 | 交付总监；避免实现误用 disc 5（=TicksInvalid） |
| **A-66-02** | docs/62 §5.1 两门禁码 exit=1，代码 `exit_code()` 为 2/6 | 表格以 docs/62（exit 1）为准；两者仅静态门禁可达，preview 运行时不返回；F4 不改 `error.rs` | 交付总监；登记后续独立维护项 |
| A-66-03 | `ObserveApi` 方法数 | 1（`project_scene`）；`scene_json`/`scene_svg` 为自由函数 | 后端照此施工（docs/64 A-64-02） |
| A-66-04 | `--world` 必填 vs 默认 `.` | docs/62「必填」= 必须解析到有效 World 根目录；实现沿用 `global` + `default_value="."` | 后端；不新增局部 `--world` |
| A-66-05 | 双产物原子性 | 一次提交、先全守卫、先全临时 fsync 再统一 rename + 读回，失败撤销 | 后端；EX-F4-11 |

---

## 十一、检查清单

- [x] `ObserveApi` 契约面（1 方法、全 `&self`、与 Q/F/V 关系、归属 contract）（§二）
- [x] `vloom preview` 完整 CLI 契约（参数/约束组合/返回体/退出码/stdout-stderr/原子写/路径守卫/双产物）（§三）
- [x] JSON 契约（Web 加载校验清单、输出示例标「示意，非黄金值」、固定键序、错误码映射全复用）（§四）
- [x] Web/CLI 同源契约（同源 GET、版本与源哈希校验、`render_settings` 私有边界、后端标识、采样）（§五）
- [x] 只读断言（7 项基线）+ 确定性断言（7 项）（§六）
- [x] 契约测试用例（正常/边界/异常/路径守卫/降级/源哈希不匹配，含 code 与 exit）（§七）
- [x] 与既有 22 条命令零语义漂移兼容性（§八）
- [x] 严格模式补充（风险/回滚/验收/监控/验证命令，标注「未实际验证」）（§九）
- [x] 与 docs/62/64/65 一致；显式裁决口径冲突；不写业务代码；示例无预填黄金 hex；单一文件交付

---

_产出：架构师 高见远 · 基线 v0.3.0 · 面向 `0.4.0`（F4）· 仅接口与 CLI 契约，不含业务代码 · 汇报对象：交付总监 齐活林。_
