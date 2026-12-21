# VibeLoom / 织界 · P3 接口契约与 CLI

> 文档编号：54 ｜ 版本：v0.3.0-P3 ｜ 阶段：Phase 4 接口设计 ｜ 产出角色：架构师 高见远
> 依据 Skill：`api.api_design_orchestrator` / `api.endpoint_contract_design` / `api.openapi_spec_generator`（映射为 Rust trait + CLI 命令面契约）/ `api.api_mock_validation`
> 执行模式：**严格模式（strict）**
> 上游：docs/51（需求与验收）、docs/52（架构）、docs/53（数据结构）、docs/26（v0.1 契约面）、docs/43（P2 契约面）
> 口径：**新增 2 个只读子命令**（`frame` / `export`）+ **1 个只读 trait**（`FrameApi`）+ **4 条规则**（SQ-05~08）+ **1 个场景**（`p3-timeline-video`）；返回体 `{ok, code, data, error}` 与退出码表**结构不变**，错误码**零新增**，成功码新增 `FRAME_OK` / `EXPORT_OK`

---

## 一、结论

- **当前判断**：P3 的契约面增量 = `FrameApi`（2 方法，全 `&self`）+ `ValidationApi` 规则集条件扩展（3 → 7 → **11**）+ 2 个新 CLI 子命令 + `verify --scenario p3-timeline-video` + `init --schema-version` 取值扩到 `{1,2,3}`、默认 3。
- **推荐动作**：① `frame`/`export` **不新增 `QueryApi::query --kind` 取值**（X3-13：避免第三处口径）；② `export` 的写盘只在 CLI 层（路径守卫 + 临时文件 + 原子 rename + 读回校验），契约面只出纯数据；③ `validate` 沿用 v0.2 失败语义（`ok=false`、`code=VALIDATE_FAIL`、`exit 4`、`data.results` 保留、`detail` 仅 FAIL 出现）。
- **是否阻塞下一步**：否。
- **最大风险**：① 帧求值误改 `eval_mode`/`tick`/事件（R-P3-01）；② `--out` 守卫漏 `..`/符号链接 → 写入 `.vibeloom/` 污染世界目录（R-P3-09）；③ `validate` 规则集扩展顺序或 `is_p2()` 误纳 9..11 → 既有 7 条断言漂移（R-P3-07）；④ 导出不原子 → 半截文件被当有效产物（R-P3-08）。

---

## 二、契约面 Trait（Rust 签名）

### 2.1 新增 `FrameApi`（`engine/vibeloom-contract/src/frame.rs`，全 `&self`）

```rust
pub trait FrameApi {
    /// 采样单帧：`&World` + compositor + 绝对时刻 t(ms) → 确定性抽象帧（含 frame_hash）
    fn frame_at(&self, compositor: &NodeId, t_ms: i64) -> Result<Frame, VlimoError>;
    /// 导出序列：i = 0..frames-1，`t_i = t0 + i*dt` → 帧序列（含 frame_hashes 与 seq_hash）
    fn export_sequence(&self, compositor: &NodeId) -> Result<FrameSequence, VlimoError>;
}

impl FrameApi for Contract {
    fn frame_at(&self, compositor: &NodeId, t_ms: i64) -> Result<Frame, VlimoError> {
        vibeloom_video::frame::frame_at(&self.world, compositor, t_ms)
    }
    fn export_sequence(&self, compositor: &NodeId) -> Result<FrameSequence, VlimoError> {
        vibeloom_video::frame::export_sequence(&self.world, compositor)
    }
}
```

- **只读保证（IV-P3-03 / IV-P3-07 / IV-P3-08）**：签名 `&self`；不调用 `persist` / `record_event` / `budget.check` / `pending_commands.insert` / `recompute_hash` / `eval_edit` / `tick_once`；不触碰 `eval_mode`。
- **单一实现**：`frame`、`export`、`verify` 三处**共用** `frame_at` / `export_sequence` → 单帧哈希与序列内对应帧哈希**逐字符相等**（FV-P3-06）。
- **不含**本次不实现在能力：不返回像素/图像、不做帧间 diff、不做 `import`（X3-01/12）。

### 2.2 `ValidationApi`（签名不变，规则集扩展）

```rust
pub const RULES_V01: &[&str] = &["acyclic", "no_dangling_port", "no_detached_state"];
pub const RULES_P2:  &[&str] = &["reach_goal", "actor_supported", "no_penetration", "goal_grounded"];
pub const RULES_P3:  &[&str] = &["camera_clear", "camera_track_clear", "keyframe_monotonic", "view_target_framed"];
```

- `validate(world)`：恒跑 `RULES_V01`（3）；**当且仅当** `world.has_p2_nodes()` 追加 `RULES_P2`（4）；**当且仅当** `world.has_p3_nodes()` 追加 `RULES_P3`（4）。顺序固定 `V01 → P2 → P3`。
  - 纯参数化世界（0..4）：**3 条**（回归不变，T-P3-20）
  - 含 P2 节点、无 P3：**7 条**（回归不变，GH-P2 场景）
  - 含 P3 节点（含同时含 P2）：**最多 11 条**
- `has_p3_nodes(world)` = 已应用 `world.nodes` 中存在 `kind.is_p3()`（disc 9..11）；`pending_commands` 未应用**不计**（与 `has_p2_nodes` 同源口径）。
- `validate_rule(world, rule)`：接受 **11** 个名字之一；未知 → `ERR_SCHEMA_INVALID`（不变）；规则属于 `RULES_P3` 且 `!has_p3_nodes(world)` → `FAIL` + `detail = "not_applicable"`（**不报错**，exit 4）；规则属于 `RULES_P2` 且 `!has_p2_nodes(world)` → 同上（既有行为保留）。
- `ValidationResult` 结构不变：`{ rule: CanonStr, result: ValidateResult, detail: Option<CanonStr> }`；`PASS` → `detail` 省略（`None`）。
- **不写事件**（`events.log` 行数不变）。

### 2.3 其余契约面

| 面 | P3 改动 |
|---|---|
| `CommandApi`（`submit/submit_batch/contains_cmd`） | 签名不变；`validate_command` 的 `NodeAdd` 准入改 `world.schema_version < kind.min_schema_version()`（docs/52 A-52-02） |
| `QueryApi`（`state/result/hash/graph/node_list/events/audit`） | 签名与 `--kind` 取值**均不变**（X3-13）；`node_list` 的 `kind` 按 `code_name()` 输出 `camera/keyframe/compositor` |
| `SnapshotApi`（`save/list/restore/replay`） | 签名不变；`restore` 版本相等校验沿用（sv ∈ {1,2,3} 由 `check_schema_version` 三档兜底） |
| `EvalApi`（`eval/step`） | 签名不变；`compute_node` 追加 disc 9/10/11 三个分支（输出 `axis` / `t` / `frames`） |
| `SemanticApi`（`actor_state/reach`） | **不变**（含 `has_p2_nodes` 前置） |

---

## 三、SQ-05~08 规则语义与 `detail` 词表（一次写死）

### 3.1 判定表

| 规则 | 判定 | PASS | FAIL `detail`（按优先级） |
|---|---|---|---|
| **SQ-05** `camera_clear` | 每个 `Camera`（`NodeId` 字节序）：base pose 的眼点与注视点**不严格落在**任一 `Box` 内部（三轴 `box.min < p < box.max`；面/棱/角贴合**允许**），且 base pose 非退化 | 全部满足；**0 个 Camera → PASS（空真）** | ① `degenerate_pose:<camera_id>`；② `eye_inside:<camera_id>:<box_id>`；③ `target_inside:<camera_id>:<box_id>` |
| **SQ-06** `camera_track_clear` | 对每台**有 ≥1 条有效关键帧绑定**的相机：在**采样时刻集合**上取 `pose(C,t)`，要求眼点不严格落在任一 `Box` 内部且姿态非退化 | 全部满足；**0 个 Keyframe → PASS（空真）**；有 Keyframe 但某相机无有效关键帧 → 该相机不采样 | ① `degenerate_pose:<t>`；② `eye_inside:<t>:<box_id>`（`t` 升序、Box 字节序首个） |
| **SQ-07** `keyframe_monotonic` | ① 每个 `Keyframe` 的 `camera` 绑定必须有效；② 每台相机的有效关键帧按 **`NodeId` 字节序升序**，其 `t` **严格递增** | 全部满足；**0 个 Keyframe → PASS（空真）** | ① `invalid_binding:<kf_id>`；② `non_monotonic:<camera_id>:<kf_id>`（指向**违反严格递增**的那个关键帧） |
| **SQ-08** `view_target_framed` | 每个 `Compositor`（字节序）：`camera` 绑定有效，且**每一帧** `i = 0..frames-1` 的 `pose(C,t_i)` 非退化、注视点 `T` 满足 §52 §6.3 视野锥判定 | 全部满足；**0 个 Compositor → PASS（空真）** | ① `invalid_binding:<comp_id>`；② `overflow`；③ `degenerate_pose:<comp_id>:<i>`；④ `target_out_of_view:<comp_id>:<i>` |

### 3.2 迭代序与优先级（**裁决 A-54-01，一次写死**）

| 规则 | 外层迭代（升序） | 内层 | 内层优先级 |
|---|---|---|---|
| `camera_clear` | `Camera` by `NodeId` | 单台相机：退化 → eye_inside → target_inside | 同左（**逐台**，首个失败相机即返回） |
| `camera_track_clear` | 有有效关键帧的相机 by `NodeId` | 采样时刻 `t` 升序 | 同左：每个 `t` 先判退化再判 eye_inside（**逐台再逐时刻**） |
| `keyframe_monotonic` | 先扫**全部** `Keyframe`（`NodeId` 升序）判 `invalid_binding`；全部有效后按相机 `NodeId` 升序逐台判严格递增 | 同左 | `invalid_binding` 为**全局第一优先**；`non_monotonic` 取首个 `(camera, kf)` 命中 |
| `view_target_framed` | `Compositor` by `NodeId` | 单合成器内：绑定 → `overflow` → 逐帧 `i` 升序 | 同左（**逐合成器**，首个失败合成器即返回） |

> 说明：`overflow` 词表**不含 id**（与 docs/51 §四 逐字一致，don't 自行加后缀）。
> 采样时刻集合（SQ-06，**唯一公式**）= 该相机全部有效 `Keyframe` 的 `t` ∪ 该相机被有效绑定的**所有** `Compositor` 的全部帧时刻 `t0+i·dt`，升序**去重**；`t_i` 计算溢出（不可达，因参数上界 `frames≤120,dt≤60000,t0≤3600000`）→ 跳过该合成器（不计入采样集）。
> 采样局限（**契约明示**）：SQ-06 只在采样时刻集合判定，**不保证**相邻采样时刻之间的连续轨迹无穿透；需逐时刻细查请用 `frame --at <t>`（只读、可任意加密采样）。

### 3.3 成本上界

SQ-05 `O(#Camera·#Box)`；SQ-06 `O((#kf + Σframes)·#Box)`（`frames ≤ 120`、命令预算 ≤ 256 → 采样次数有上界）；SQ-08 `O(Σframes)`；SQ-07 `O(#kf log #kf)`。全部只读、无壁钟、无分配爆炸。

### 3.4 `validate` 输出（`results[]` 形状兼容；FAIL 追加 `detail`）

```jsonc
// 全过（exit 0）—— 含 P3 世界，11 条
{ "ok": true, "code": "VALIDATE_OK", "data": {
    "results": [
      {"rule":"acyclic","result":"PASS"}, {"rule":"no_dangling_port","result":"PASS"}, {"rule":"no_detached_state","result":"PASS"},
      {"rule":"reach_goal","result":"PASS"}, {"rule":"actor_supported","result":"PASS"},
      {"rule":"no_penetration","result":"PASS"}, {"rule":"goal_grounded","result":"PASS"},
      {"rule":"camera_clear","result":"PASS"}, {"rule":"camera_track_clear","result":"PASS"},
      {"rule":"keyframe_monotonic","result":"PASS"}, {"rule":"view_target_framed","result":"PASS"}
    ], "all_passed": true }, "error": null }

// 负例（exit 4，规则集合精确断言）
{ "ok": false, "code": "VALIDATE_FAIL", "data": {
    "results": [ /* 10 条 PASS，1 条： */
      {"rule":"keyframe_monotonic","result":"FAIL","detail":"non_monotonic:n4:n6"} ],
    "all_passed": false }, "error": "VALIDATE_FAIL" }
```

- 规则名前端投影：`results[]` 顺序 = `RULES_V01 ∪ RULES_P2 ∪ RULES_P3`（按启用条件裁剪）。
- CLI stdout 的 JSON 键序 = `serde_json` 字典序（既有行为，docs/52 A-52-06）；上表字段序为阅读序。

---

## 四、CLI 契约

### 4.1 新增子命令

| 命令 | 参数 | 成功 code / 退出码 | `data` |
|---|---|---|---|
| `vloom frame` | `--compositor <id>`（必填）、`--at <t_ms>`（必填，`t ≥ 0`） | `FRAME_OK` / 0 | `{compositor, camera, t, width, height, eye:[3], target:[3], axis, visible:[…], frame_hash, source_hash}` |
| `vloom export` | `--compositor <id>`（必填）、`--out <file>`（必填） | `EXPORT_OK` / 0 | `{out, compositor, camera, frames, t0, dt, width, height, frame_hashes:[…], seq_hash, source_hash, bytes}` |

`data` 字段类型：`compositor/camera/out` 为字符串；`t/t0/dt/width/height/bytes` 为整数；`frames` 为整数（帧数）；`eye/target` 为 3 元整数数组；`axis` 为 `0|1|2`；`visible` 为字符串数组（`NodeId`，字节序升序，可为 `[]`）；`frame_hash/seq_hash/source_hash` 为 `"0x"+64hex`。

示例（`frame`，场景 `p3-timeline-video` 的 `at=100`）：

```jsonc
{ "ok": true, "code": "FRAME_OK", "data": {
    "axis": 0, "camera": "n4", "compositor": "n7",
    "eye": [2000, 1450, 1200], "frame_hash": "<GH-P3-02>",
    "height": 360, "source_hash": "<H1>", "t": 100,
    "target": [500, 1450, 200], "visible": ["n1"], "width": 640 }, "error": null }
```

示例（`export`）：

```jsonc
{ "ok": true, "code": "EXPORT_OK", "data": {
    "bytes": 512, "camera": "n4", "compositor": "n7", "dt": 100,
    "frame_hashes": ["<GH-P3-01>","<GH-P3-02>","<GH-P3-03>"],
    "frames": 3, "height": 360, "out": "/tmp/out.json",
    "seq_hash": "<GH-P3-04>", "source_hash": "<H1>", "t0": 0, "width": 640 }, "error": null }
```

> `bytes` = 导出文件字节数；两次导出（不同 `--out`）必须 `bytes` 相等且文件字节相同（不同磁盘路径不影响内容）。

### 4.2 错误映射（错误码零新增）

| 场景 | code | 退出码 |
|---|---|---|
| `--compositor` 节点不存在 | `ERR_NODE_NOT_FOUND` | 2 |
| 目标节点不是 `Compositor` | `ERR_PARAM_TYPE` | 2 |
| `camera` 绑定无效（`Keyframe`/`Compositor` 未绑或绑到非 `Camera`） | `ERR_PARAM_TYPE` | 2 |
| `--at < 0` | `ERR_PARAM_TYPE` | 2 |
| `--out` 为空、或解析后位于 `<world>/.vibeloom/` 之下 | `ERR_PARAM_TYPE` | 2 |
| 姿态退化（`P == T`，含 base pose 与关键帧姿态） | `EVAL_ERROR` | 1 |
| `i128`/`i64` 溢出（`div_euclid` 中间量、回写 `i64`、`t0+(frames−1)·dt`） | `EVAL_ERROR` | 1 |
| 导出写盘失败（父目录不存在 / 无权限 / rename 失败 / 写盘 IO 错） | `PERSIST_FAIL` | 1 |
| 导出落盘后校验失败（读回字节 ≠ 内存序列化字节） | `PERSIST_FAIL` | 1 |
| `--compositor`/`--at`/`--out` 缺参或字面量无法解析（clap 层） | clap 用法错误 | 2 |

**失败即零副作用**：任一错误路径下 `world.bin` / `events.log` 字节不变、`hash`/`tick`/`rng`/`eval_mode`/`pending` 不变、**不产生半截导出文件**。

### 4.3 检查次序（唯一，防"先写文件再报错"）

`frame`：① 参数解析（clap）→ ② 打开 Contract（**只读**，不 persist）→ ③ `frame_at`（节点存在 → 类型 → `t≥0` → 绑定 → 姿态/溢出）→ ④ 输出 `FRAME_OK`。

`export`：① 参数解析（clap）→ ② **`--out` 路径守卫**（不依赖世界状态，先于任何求值）→ ③ 打开 Contract → ④ `export_sequence`（节点存在 → 类型 → 绑定 → 逐帧/溢出）→ ⑤ `export_json` → ⑥ `write_export_file`（临时文件 + fsync + 原子 rename + 读回校验）→ ⑦ 输出 `EXPORT_OK`。

### 4.4 `--out` 路径守卫与原子写（安全要点）

```rust
/// ① 空路径 → ERR_PARAM_TYPE；② 规范化后位于 `<world>/.vibeloom/` 之下 → ERR_PARAM_TYPE
pub fn guard_out_path(world_root: &Path, out: &Path) -> Result<(), VlimoError>;
/// ③ 父目录不存在/不可写 → PERSIST_FAIL；④ 写临时文件 → fsync → rename；⑤ 读回比对 → PERSIST_FAIL
pub fn write_export_file(out: &Path, expected: &str) -> Result<u64, VlimoError>;
```

- 规范化做法（防 `..` 与符号链接绕过）：先**词法归一**（消除 `.` / `..`）；若父目录存在则对其 `std::fs::canonicalize`，并与 `canonicalize(<world>/.vibeloom)` 比较前缀；父目录不存在时按词法归一结果比较。命中任一 → `ERR_PARAM_TYPE`。
- 临时文件名 = `<out>.tmp-<pid>`（内容不含文件名/时间戳）；写成功后 `rename` 覆盖目标；`rename` 失败 → 删除临时文件并 `PERSIST_FAIL`（目标文件保持原样）。
- **不得**写入 `<world>/.vibeloom/`、不得触碰 `world.bin` / `events.log` / `snapshots/`；**不得**因 `--pretty` 改变文件字节（docs/52 A-52-05）。
- `export` 不回读导出文件（本轮无 `import`，X3-12）——写后读回**仅用于校验**，不解析、不入状态。

### 4.5 兼容与不新增（明确不做）

| 项 | 结论 |
|---|---|
| `query --kind` | **不新增取值**（X3-13）：`frame`/`export` 是该能力唯一入口 |
| `validate --rule` | 取值扩到 11 个名字；未知仍 `ERR_SCHEMA_INVALID` |
| `init --schema-version` | 接受 `1|2|3`，**默认 3**；其他值 `ERR_SCHEMA_INVALID`（exit 2），不创建目录 |
| `node add --type` | 取值扩到 `camera|keyframe|compositor`；sv < 3 → `ERR_SCHEMA_VERSION_UNSUPPORTED`（exit 2） |
| `link --to <camera|keyframe|compositor>` | `--input camera` 对 `Keyframe`/`Compositor` 合法（来源任意节点类型，结构校验）；`--input camera` 对 `Camera`/`Box`/`Actor`/`Goal` → `ERR_PARAM_TYPE`（`input_ports()` 判定） |
| 既有命令（`graph`/`eval`/`step`/`hash`/`events`/`audit`/`snapshot *`/`replay`/`node list|remove`/`unlink`） | **零接口变更** |
| 既有 verify 场景（`save-step-restore`、`replay`、`p2-cross-domain`） | **零行为变更**（RF-P3-02） |

---

## 五、`init --schema-version` 与 `verify` 命令行契约（补充）

```bash
vloom --world /tmp/vl-p3 init                      # 默认 schema_version=3（GH-P3-00）
vloom --world /tmp/vl-p3 init --schema-version 1   # 复现 GH-01
vloom --world /tmp/vl-p3 init --schema-version 2   # 复现 GH-02
vloom --world /tmp/vl-p3 node add --type camera --params x=2000 --params y=500 ...
vloom --world /tmp/vl-p3 link --from n4 --to n5 --input camera
vloom --world /tmp/vl-p3 step --ticks 1
vloom --world /tmp/vl-p3 frame --compositor n7 --at 100
vloom --world /tmp/vl-p3 export --compositor n7 --out /tmp/f1.json
vloom --world /tmp/vl-p3 validate
vloom verify --scenario p3-timeline-video
```

- `init` 输出 `data` 形状不变：`{world_id, hash, schema_version}`（`schema_version` 现为 3）。
- `verify` 不读取/不修改 `--world`；临时目录 `std::env::temp_dir()/vloom_verify_p3_<pid>_timeline`。

---

## 六、`verify --scenario p3-timeline-video` 场景契约

**性质**：自包含确定性场景、CI 硬门禁；独立临时目录；结束（无论成败）清理；全部走契约面（非 CLI 子进程）。

**场景图**（7 节点，`init(sv=3, seed=0)`）：`n1 Box(0,0,0,1000,1000,200)`、`n2 Actor(radius=200,height=800,x=500,y=500,z=200)`、`n3 Goal(300,300,200,400,400,100,horizon=3)`、`n4 Camera(2000,500,1200,500,500,200,4000,3000)`、`n5 Keyframe(t=0,2000,500,1200,500,500,200)`、`n6 Keyframe(t=200,2000,2400,1200,500,2400,200)`、`n7 Compositor(640,360,3,0,100)`；边 `l1: n4.out→n5.camera`、`l2: n4.out→n6.camera`、`l3: n4.out→n7.camera`。

**逐帧期望**：见表（docs/52 §九；已手算核对）。`axis=0`（`|Δx|=1500 > |Δz|=1000`）；帧 0/1 `visible=["n1"]`、帧 2 `visible=[]`。

| 步 | 动作 | 断言 |
|---|---|---|
| 1 | `init(sv=3, seed=0)` | `hash == GH-P3-00`；`schema_version == 3` |
| 2 | 7 条 `NodeAdd`（n1→n7 顺序） | 均 `PENDING`（`submit` 成功） |
| 3 | `step 1`（tick=1） | 7 节点全部应用；无 `MoveRule` → 无规则步进；记 `H0 = hash` |
| 4 | 3 条 `Link`（l1/l2/l3，`--from n4 --input camera`） | 均 `PENDING`（pending 进哈希 → 哈希变化属既有口径；图状态零变更） |
| 5 | `step 1`（tick=2） | 3 边应用；记 `H1 = hash`；`H1 ≠ H0` |
| 6 | `snapshot save("p3-base")` | 得 `S0`；`S0.hash == H1` |
| 7 | 取基线向量 `B` | `B = (sha256(world.bin), events.log 行数, hash, tick, rng.state, pending 条数, eval_mode)` |
| 8 | `export_sequence(n7)` | `frames == 3`；`frame_hashes == [GH-P3-01, GH-P3-02, GH-P3-03]`；`seq_hash == GH-P3-04`；`source_hash == H1` |
| 9 | 比对 `B` | 七项**逐项与步 7 完全相同**（零污染硬断言） |
| 10 | 二次独立 `export`（不同 `--out`，落临时目录） | 两文件**字节完全相同**（`write_export_file` 读回校验通过）；`bytes` 相等；`seq_hash` 与逐帧哈希相同 |
| 11 | `frame(n7, at=0/100/200)` | 三次 `frame_hash == GH-P3-01/02/03`，且与步 8 的 `frame_hashes` 逐项相等；`eye/target/axis/visible` 与逐帧表一致；`B` 不变 |
| 12 | `frame(n7, at=250)` | `FRAME_OK`；姿态 == `n6` 姿态（右端夹取：eye `(2000,2400,1200)`、target `(500,2400,200)`）；`B` 仍不变 |
| 13 | `validate` | **恰好 11 条**，规则名序列 == `RULES_V01 ∪ RULES_P2 ∪ RULES_P3`，全 `PASS` |
| 14 | 负例：`set-param(n5,t=400)` → `step 1`（tick=3） | 命令应用；`validate` 的 FAIL 集合**恰为** `{keyframe_monotonic: "non_monotonic:n4:n6"}`，其余 10 条 `PASS` |
| 15 | `restore(S0)` | `hash == H1`（逐字节回退）；再 `export_sequence(n7)` → 帧哈希/序列哈希与步 8 相同（DH-P3-04） |
| 16 | 清理临时目录 | 无论成败 |

**成功输出**（`code=REPLAY_MATCH`，exit 0）：

```jsonc
{ "ok": true, "code": "REPLAY_MATCH", "data": {
    "scenario": "p3-timeline-video", "passed": true,
    "expected": "<GH-P3-04>", "actual": "<GH-P3-04>",
    "frame_hashes": ["<GH-P3-01>","<GH-P3-02>","<GH-P3-03>"],
    "rules": 11 }, "error": null }
```

**失败映射**：帧哈希/序列哈希/基线向量不一致 → `HASH_MISMATCH`（exit 6，`data = {scenario, passed:false, expected, actual}`）；规则集条数/名序/规则级 PASS-FAIL 集合不符 → `VALIDATE_FAIL`（exit 4，`data = {scenario, passed:false}`）；意外契约错误 → 透传其 code 与退出码。

> 场景内**不**断言世界哈希绝对值（`H0`/`H1` 只做关系断言）；世界状态绝对锚定由 `frame_hash` 内的 `source_hash` 间接锁定。

**回填的黄金值常量（双端一致后回填，docs/28 §八 / docs/56）**：

| 常量 | 值 | 用途 |
|---|---|---|
| `GH_P3_00` | `0x316c5569c013dfe16bddf5ce78017ce0e305cdf2874441ab639eb803371c7274` | 场景步 1（`init` 默认 sv=3） |
| `GH_P3_01/02/03` | `0xe1b31edf…bf9c` / `0x67df9919…5ae` / `0xf56d8f54…8b5` | 步 8/10/11/15 逐帧哈希 |
| `GH_P3_04` | `0xc8c6d5fc55683d954508bc08a6322b2453f98580d5024b79549470f2a04fffee` | 步 8/15 `seq_hash` |

> 实测输出（`vloom verify --scenario p3-timeline-video`）：`{"ok":true,"code":"REPLAY_MATCH","data":{"actual":"0xc8c6d5fc…fffee","expected":"0xc8c6d5fc…fffee","frame_hashes":["0xe1b31edf…bf9c","0x67df9919…5ae","0xf56d8f54…8b5"],"passed":true,"rules":11,"scenario":"p3-timeline-video"},"error":null}`（exit 0）。
> 注：CLI 分次提交 `link` 时 `LinkId` 顺序与自包含场景不同（docs/56 D-04），绝对帧哈希以本自包含场景为门禁。

---

## 七、契约变更汇总（给后端的落地清单）

| 文件 | 变更 |
|---|---|
| `engine/vibeloom-contract/src/frame.rs`（新） | `FrameApi` + `impl for Contract` + `ExportFile`/`ExportItem`/`export_json` |
| `engine/vibeloom-contract/src/validation.rs` | `RULES_P3`；`validate` 追加 `if world.has_p3_nodes()` 分支；`outcome` 追加 4 个 `camera_clear|camera_track_clear|keyframe_monotonic|view_target_framed` 分支（`!has_p3_nodes` → `FAIL("not_applicable")`）；`outcome_of_p3` 适配 `vibeloom_video::checks::CheckOutcome` |
| `engine/vibeloom-contract/src/lib.rs` | `pub mod frame;` + 重导出；`DEFAULT_SCHEMA_VERSION = 3` |
| `engine/vibeloom-contract/src/query.rs` | **零改动** |
| `cli/vloom/src/main.rs` | `Cmd::Frame { compositor: String, at: i64 }`、`Cmd::Export { compositor: String, out: PathBuf }`；`#[command(version = "0.3.0")]`；`init --schema-version` 默认 `3` |
| `cli/vloom/src/commands/frame.rs`（新） | `frame_cmd` / `export_cmd` / `guard_out_path` / `write_export_file` |
| `cli/vloom/src/commands/verify.rs` | `"p3-timeline-video" => run_p3_timeline_video(pretty)`；`GH_P3_00..04` 常量（**禁预填**）；`p3_timeline_video(tmp)` |
| `cli/vloom/Cargo.toml` | `sha2.workspace = true`（基线向量 `sha256(world.bin)`） |

---

## 八、待确认项

| 编号 | 项 | 本文取定 | 需确认方 |
|---|---|---|---|
| A-54-01 | SQ-05/SQ-06/SQ-08 的迭代序与优先级 | 逐相机/逐合成器外层升序，内层按 docs/51 词表优先级；`keyframe_monotonic` 的 `invalid_binding` 为全局第一优先 | 主理人（不改契约结构，仅确定首个 FAIL 命中点） |
| A-54-02 | `frame`/`export` 成功码 | 新增 `FRAME_OK` / `EXPORT_OK`（成功码非枚举成员） | 主理人 |
| A-54-03 | `--out` 守卫的目录边界 | 仅拒 `<world>/.vibeloom/` **之下**；世界目录内其它位置（如 `<world>/export.json`）**允许** | 主理人（如要求"世界目录一律禁写"需改 FV-P3-10） |
| A-54-04 | `export` 的 `data.bytes` | 文件字节数（含末尾 LF） | 无异议默认 |
| A-54-05 | clap 解析失败的输出形态 | 沿用 clap 默认（exit 2，非 `{ok,code,...}` 包装，与既有命令一致） | 无异议默认 |
