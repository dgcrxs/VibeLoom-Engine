# VibeLoom / 织界 · P3 架构与 crate 划分（时间轴与视频求值）

> 文档编号：52 ｜ 版本：v0.3.0-P3 ｜ 阶段：Phase 4 架构设计 ｜ 产出角色：架构师 高见远
> 依据 Skill：`architecture.architecture_blueprint` / `architecture.repo_structure_standard` / `architecture.environment_strategy` / `architecture.cache_strategy` / `architecture.security_architecture`
> 执行模式：**严格模式（strict）**
> 上游输入：docs/51（P3 需求与验收，**唯一需求裁决**）+ 41~45（P2 架构/数据/契约/测试/一致性）+ 15/22/26/28（v0.1 锁定决策）
> 下游：docs/53（数据结构与枚举）、docs/54（接口契约与 CLI）、docs/55（测试与风险）
> 范围：**只做架构与契约设计**，不改源码、不改 `Cargo.toml`、不 commit；后端按本文清单落地

---

## 一、结论

- **当前判断**：P3 不新建 World、不新增命令判别式、不新增事件判别式、不新增 `VlimoError` 判别式、不改投影/快照/编码/世界哈希公式；只追加 3 个内建节点（disc 9~11）与 **1 个新的纯函数领域 crate `vibeloom-video`**（帧采样 / 姿态插值 / 视野锥 / 序列导出），契约面新增 1 个只读 trait `FrameApi`（2 方法，全 `&self`）+ 2 个新 CLI 子命令（`frame` / `export`）+ 4 条不变量规则（SQ-05~08）+ 1 个 verify 场景（`p3-timeline-video`）。
- **推荐动作**：① **独立 crate `vibeloom-video`**（依赖 `vibeloom-world` + `vibeloom-geom`，不依赖 eval/contract/game）——理由见 §二.3；② 帧求值所有入口 `fn(..., &World)` 或 `&self`，**零 `&mut World`**；③ 帧/序列哈希走**独立哈希域**（与 `DOMAIN_SEP` 永不可互换）；④ `schema_version` 支持集扩到 `{1,2,3}`、`init` 默认 3、节点准入改为**单调版本阶** `min_schema_version()`；⑤ `is_p2()` 保持 5..8、新增 `is_p3()`。
- **是否阻塞下一步**：否。依赖方向、文件落点、哈希预映像、公式与平局规则、校验优先级、CLI 契约一次写死，后端可照图施工。
- **最大风险**：① 帧求值顺手写 `eval_mode`/`tick`/事件 → 世界哈希漂移（R-P3-01）；② 插值除法口径不写死（R-P3-02）；③ 域分隔串长度注释与实际字节不一致被误当编码参数（本文裁决 A-52-01）；④ `is_p2()` 误纳 9..11 导致 P2 规则集与 GH-P2 漂移（R-P3-07）；⑤ `init` 默认升 3 打乱 `init → GH-02` 断言（R-P3-04，已登记口径变更）。

---

## 二、新增 crate 与依赖方向

### 2.1 依赖图（P3 终态）

```text
                       ┌──────────────┐
                       │  vloom (bin) │  CLI 外壳（新增 frame / export）
                       └──────┬───────┘
                              │
                    ┌─────────▼────────────┐
                    │  vibeloom-contract   │ L2 契约面（+ FrameApi / + RULES_P3）
                    └─┬────┬────┬────┬─────┘
        ┌─────────────┘    │    │    └──────────────┐
        ▼                  ▼    ▼                   ▼
┌──────────────┐   ┌──────────────┐        ┌──────────────┐
│ vibeloom-eval│   │vibeloom-world│        │vibeloom-abi  │
│ 统一求值器    │──►│ ★状态主权★   │        │ ABI 预留      │
└──┬────┬───┬──┘   └──────▲───────┘        └──────────────┘
   │    │   │             │
   │    │   └─────────┐   │
   ▼    ▼             ▼   │
┌──────────────┐  ┌───────────────┐   （game → world, geom）
│vibeloom-game │  │vibeloom-video │   （video → world, geom）
│ P2 规则领域   │  │ P3 时间轴/帧  │
└──┬───────────┘  └──┬────────────┘
   ▼                 ▼
┌──────────────────────────┐
│      vibeloom-geom       │ 叶子 crate：整数 AABB 谓词（新增 2 个纯追加谓词）
└──────────────────────────┘
```

### 2.2 依赖白名单（唯一权威，禁止表外依赖）

| crate | 允许依赖（内部） | 禁止 |
|---|---|---|
| `vibeloom-geom` | 无（仅 `std`） | 不变（禁依赖任何内部 crate / serde / 浮点库） |
| `vibeloom-video`（**新增**） | `vibeloom-world`、`vibeloom-geom` | **禁依赖 eval / contract / game / cli**；禁 `std::fs`；禁全局/静态可变状态；禁 `serde_json`（JSON 序列化归 contract） |
| `vibeloom-game` | 不变 | 不变 |
| `vibeloom-world` | 不变 | **禁依赖 video / game / geom / eval / contract**（防反向依赖） |
| `vibeloom-eval` | 既有 + 新增 `vibeloom-video`（仅 `compute_node` 取三类节点输出值） | 禁依赖 contract / cli |
| `vibeloom-contract` | 既有 + 新增 `vibeloom-video`（`FrameApi` + 规则适配） | 禁依赖 cli |
| `vibeloom-abi` | 不变 | 不变 |
| `vloom`（CLI） | 既有 + 新增 `sha2`（verify 基线向量 `sha256(world.bin)`） | 禁直连 world/video 实现业务规则（经 contract 重导出） |

> `vibeloom-video` 的 Cargo 依赖：`vibeloom-world`、`vibeloom-geom`、`serde`、`postcard`、`sha2`（**无** thiserror：统一复用 `VlimoError`；**无** serde_json）。

### 2.3 为什么独立 crate（而非并入 `vibeloom-eval`）——裁决 A-52-01

| 理由 | 说明 |
|---|---|
| 语义边界 | `eval` 是"变更驱动的求值器"（`&mut World`、dirty 集合、缓存指纹、tick）；P3 帧求值是"**只读观察者**"（`&World`、无缓存、无 tick、无事件）。混在一起后 `check_no_mut_world.sh` 无法按文件粒度设卡，`&mut` 极易漏入帧路径 |
| 可审计性 | 独立 crate 可整体 grep 门禁：`&mut World` 零命中、`std::fs` 零命中、浮点零命中（docs/55 §三） |
| 依赖可控 | `video` 不需要 `eval`/`game`/`postcard` 外的任何东西；并入 eval 会让帧求值间接获得 `game` 的全部能力（例如误调 rollout） |
| 先例一致 | 与 P2 的 `vibeloom-geom` / `vibeloom-game` 同构（领域 crate 三铁律，docs/41 §2.3） |
| 迁移成本 | 若并入 eval：只需把 `engine/vibeloom-video/src/*` 移入 `engine/vibeloom-eval/src/video/` 并调整 `Cargo.toml`；**哈希、契约、CLI 零改动**（无外部可观测差异） |

### 2.4 领域 crate 三条铁律（对 `vibeloom-video` 同样生效）

1. **零独立状态**：禁 `static`/`lazy_static`/`thread_local`/`OnceLock`/`Mutex`/`RwLock`/全局缓存/`std::fs`。相机、关键帧、合成器参数唯一驻留 `World.nodes[*].params`。
2. **纯函数进出**：一律 `fn(&World, …) -> Result<纯数据, VlimoError>` 或 `fn(几何/整数) -> 值`；**绝不接收 `&mut World`**。
3. **确定性**：禁 `SystemTime`/`Instant`/`rand`/`HashMap`/`HashSet`；遍历一律 `BTreeMap`（`NodeId` 字节序）；禁 `f32`/`f64`/`sqrt`/`powf`/`to_radians`/`sin`/`cos`。

---

## 三、文件布局（新增/修改清单，给后端）

```text
engine/
├── vibeloom-video/                     # 【新增】P3 只读时间轴/帧求值领域 crate
│   ├── Cargo.toml                      # deps: world, geom, serde, postcard, sha2
│   └── src/
│       ├── lib.rs                      # 模块聚合 + 重导出（FRAME_DOMAIN_SEP / SEQ_DOMAIN_SEP / 全部类型）
│       ├── time.rs                     # 关键帧排序键、pose_at（夹取/插值，i128 + div_euclid）
│       ├── frustum.rs                  # axis_of / in_view（乘性锥判据）/ box_center（x + (sx>>1)）
│       ├── frame.rs                    # Frame / FrameProjection / FrameSequence / frame_at / export_sequence / frame_hash / seq_hash
│       ├── export.rs                   # frame_hashes / seq_hash 组装（纯，无 IO）
│       ├── binding.rs                  # camera_binding_of（唯一绑定有效性判定）
│       ├── checks.rs                   # SQ-05~08 → CheckOutcome{passed, detail}
│       └── eval.rs                     # camera_output / keyframe_output / compositor_output
├── vibeloom-geom/src/
│   └── aabb.rs                         # 【修改·纯追加】Aabb::contains_point_open / Aabb::center_i128（既有谓词零改动）
├── vibeloom-world/src/
│   ├── types.rs                        # 【修改】NodeType 9..11 + code_name/param_names/validate_*/input_ports/is_p3/min_schema_version
│   ├── world.rs                        # 【修改】SCHEMA_VERSION_SUPPORTED=[1,2,3]；check_schema_version 三档；has_p3_nodes
│   └── txn.rs                          # 【修改】NodeAdd 准入改为 min_schema_version() 单调阶
├── vibeloom-eval/src/
│   └── evaluator.rs                    # 【修改】compute_node 追加 disc 9/10/11 三个分支
└── vibeloom-contract/src/
    ├── frame.rs                        # 【新增】FrameApi trait + Contract impl + export_json/ExportFile/ExportItem
    ├── validation.rs                   # 【修改】RULES_P3 + has_p3_nodes 条件扩展 + 4 条 outcome 分支
    └── lib.rs                          # 【修改】mod frame; pub use frame::{FrameApi, Frame, FrameSequence, export_json}
cli/vloom/src/
├── main.rs                             # 【修改】Cmd::Frame{compositor,at} / Cmd::Export{compositor,out}；version 0.3.0
└── commands/
    ├── mod.rs                          # 【修改】pub mod frame;
    ├── frame.rs                        # 【新增】frame_cmd / export_cmd / guard_out_path / write_export_file
    └── verify.rs                       # 【修改】--scenario p3-timeline-video + GH_P3_00..04 常量
scripts/
├── gen_gh_p3.py                        # 【新增】独立参考实现（projection + frame/seq hash 自算）
├── check_no_mut_world.sh               # 【修改】TARGETS 追加 frame.rs 与 vibeloom-video/src；trait 签名扫描扩 frame_at|export_sequence
└── check_p2_determinism.sh             # 【修改】领域 crate 列表追加 vibeloom-video/src；依赖白名单追加 video/world 反向检查
tests/qa/05_p3_timeline_video.sh        # 【新增】CLI 端到端 + 基线向量复核脚本（可选，见 docs/55）
Cargo.toml                              # 【修改】members + vibeloom-video；workspace.dependencies + vibeloom-video；version → 0.3.0
```

> **不新增 `build.rs`**；`engine/vibeloom-abi` 零改动；`engine/vibeloom-eval/src/render.rs`（`RenderFrame` 占位）**逐字节零改动、不实现**（docs/51 §3.1-8）。

---

## 四、零污染架构（逐条落点，可静态/动态检查）

帧求值全程（`frame_at` / `export_sequence` / `frame` 命令 / `export` 命令 / verify 场景）：

| 序 | 约束 | 架构落点 | 检查手段 |
|---|---|---|---|
| 1 | 零 `&mut World` | `FrameApi` 全 `&self`；`vibeloom-video` 所有函数入参 `&World` | `check_no_mut_world.sh` 扩表；`cargo build` 类型系统 |
| 2 | 不改 `world.bin` | `frame`/`export` 命令**不调用** `Contract::persist`；契约面无 `&mut self` | 场景步 9/11/12 比对 `sha256(world.bin)`（T-P3-21） |
| 3 | 不改 `hash`/`tick`/`rng`/`eval_mode`/`nodes`/`edges`/`pending`/`components`/`resources` | 只读 `world.nodes`/`world.edges`/`world.hash()`；`EvalMode::Render` 零使用 | 同上；`grep -rn "Render" engine cli`（仅 `render.rs` 占位 + `EvalMode::Render` 定义） |
| 4 | 不追加事件 | 无 `record_event`；不调用任何 `EventLog::append` | `events.log` 行数比对（T-P3-21） |
| 5 | 不消费预算 / 不入队 / 不 `recompute_hash` | 无 `budget.check`、无 `pending_commands.insert`、无 `world.recompute_hash()` | 类型系统（`&self`）+ 单测 |
| 6 | 只看**已应用**节点 | 只读 `world.nodes`/`world.edges`（`pending_commands` 仅经 `world.hash()` 的既存值间接覆盖，不被当作节点遍历） | 单测（pending 未应用不计入 camera/keyframe/compositor 解析） |
| 7 | 不读壁钟/随机 | 无 `SystemTime`/`Instant::now`/`thread_rng`/`rand::`；无 `HashMap`/`HashSet` | `check_p2_determinism.sh` 全仓 grep（含 `engine/vibeloom-video/src`） |
| 8 | `RenderFrame` 占位不动 | `render.rs` 零改动 | `git diff --exit-code engine/vibeloom-eval/src/render.rs` |
| 9 | `export` 只写 `--out` | 写盘仅在 `cli/vloom/src/commands/frame.rs::write_export_file`；`vibeloom-video` 内 `std::fs` 零命中；`--out` 路径守卫 | `grep -rn "std::fs" engine/vibeloom-video/src` 空；FV-P3-10（`.vibeloom/` 拒绝） |

**禁止项补充**：`frame`/`export` 不得 `eval_edit` / `tick_once` / `apply_pending` / `validate`（`validate` 仅独立命令面）；不得为帧求值新增缓存字段（`Frame` 是**临时值**，不入 `Node.value_cache`、不进快照、不进哈希投影）。

---

## 五、枚举 / 参数 / 语义（对照 docs/51 §二）

### 5.1 `NodeType` 追加（只追加 9/10/11，0..8 原样）

| disc | 变体 | `code_name()`（CLI `--type` / JSON `kind`） | 输入端口 `input_ports()` | 输出值（`value_cache`，不进哈希） |
|---|---|---|---|---|
| **9** | `Camera` | `camera` | `&[]` | `axis`（`0=x/1=y/2=z`）；退化 → `EVAL_ERROR` |
| **10** | `Keyframe` | `keyframe` | `&["camera"]` | `t`（本关键帧时刻 ms） |
| **11** | `Compositor` | `compositor` | `&["camera"]` | `frames`（帧数） |

- `code_name` **不得**缩写（`camera` 就是 `camera`，不是 `cam`）；`from_code_name` 大小写不敏感；未命中仍 `ERR_NODE_TYPE_UNKNOWN`。
- `is_p2()` **保持** `5..8`（**严禁**纳入 9..11）；新增 `is_p3()` = `9..11`；新增 `min_schema_version()`：`0..4 → 1`、`5..8 → 2`、`9..11 → 3`。

### 5.2 参数精确规格（全必填、无默认、`LeI64`、键集合闭合）

| 类型 | 精确键集合（`param_names()`，顺序按 docs/51 §二表） | **编码序**（`BTreeMap` UTF-8 字节序，唯一权威） | 单键约束（越界/缺/多 → `ERR_PARAM_TYPE`） |
|---|---|---|---|
| `Camera` | `x, y, z, tx, ty, tz, far, half_span`（8） | `far, half_span, tx, ty, tz, x, y, z` | `far > 0`；`half_span > 0`；其余任意 i64 |
| `Keyframe` | `t, x, y, z, tx, ty, tz`（7） | `t, tx, ty, tz, x, y, z` | `t ≥ 0`；其余任意 i64 |
| `Compositor` | `w, h, frames, t0, dt`（5） | `dt, frames, h, t0, w` | `1 ≤ w ≤ 4096`；`1 ≤ h ≤ 4096`；`1 ≤ frames ≤ 120`；`0 ≤ t0 ≤ 3_600_000`；`1 ≤ dt ≤ 60_000` |

- 全部约束**单键独立**（`>0` / `区间`），`set-param` 逐键校验完备，无"中间非法态"（docs/42 §3.1 铁律）。
- 判定入口唯一：`NodeType::validate_params`（整表）与 `NodeType::validate_param_value`（单键），`node add` / `node set-param` / `txn::validate_command`（tick 二次校验）共用；CLI **不重复实现**。
- 跨键条件（`t0+(frames−1)·dt` 上界、姿态退化、绑定有效性）**不进参数校验**，只进求值期守卫（`EVAL_ERROR`）与不变量（SQ-05~08）。
- 参数个数上限 8（P2 为 7）；`node add` 成本仍 10；预算 `256 / 10000` **不变**。

### 5.3 语义摘要（整数，无浮点/无矩阵/无四元数）

- `Camera`：眼点 `P=(x,y,z)`、注视点 `T=(tx,ty,tz)`、可见深度上限 `far`、`far` 深度处横截面半宽 `half_span`（针孔锥的整数近似；**无** `near`、**无** 旋转/透视除法）。
- `Keyframe`：绝对时刻 `t` 上一整套姿态 `(P,T)`；多个 `Keyframe` 经各自 `camera` 端口绑到同一相机 → 该相机的**姿态轨迹**（与 `MoveRule → actor` 同构）。
- `Compositor`：一次出片任务 `w×h`（抽象栅格单位）、`frames` 帧、首帧时刻 `t0`、帧间隔 `dt`；第 `i` 帧时刻 `t_i = t0 + i·dt`（0 基）；帧内容 = 确定性可序列化的**抽象帧**。

### 5.4 求值（EDIT，纯函数）

`Camera → axis`（`Δ = T−P`，取 `|Δ|` 最大轴，平局按 `x→y→z`；`Δ=0` 退化 → `EVAL_ERROR`）；`Keyframe → t`；`Compositor → frames`。
三者的输出**只依赖自身 params**（无跨节点/跨边依赖）→ **不改** `eval_incremental` 的 P2 观察者规则（dirty 不并入 P3 节点）；缓存指纹沿用 `kind + params + inputs` 口径。

### 5.5 绑定有效性（唯一判定，与 docs/42 §3.4 同构）

```rust
/// 节点 N（Keyframe / Compositor）的 camera 绑定有效 ⇔ 下列五条全成立；否则 None。
pub fn camera_binding_of(world: &World, node_id: &NodeId) -> Option<NodeId>;
```

1. `N.inputs["camera"] = lid` 存在；2. `edges[lid]` 存在；3. `edge.to_node == N`；4. `edge.to_port == "camera"`；5. `nodes[edge.from_node].kind == Camera`。

- 无效绑定**不报错**（结构性 `link` 仍接受）；由不变量暴露（`invalid_binding:<id>`）；`frame`/`export` 遇无效绑定 → `ERR_PARAM_TYPE`（exit 2）。
- **不要求唯一性**：相机 / 关键帧 / 合成器数量均不受限；多 `Compositor` 可绑同一相机；多相机世界合法。
- 落点唯一：`vibeloom-video::binding::camera_binding_of`；`checks.rs`（SQ-07/SQ-08）、`frame.rs`、`time.rs` 共用。

---

## 六、时间基与姿态求值（唯一实现，含整除口径）

### 6.1 排序键（唯一）

对相机 `C` 与其**全部有效绑定**的 `Keyframe`，按 **`(t, NodeId 字节序)`** 升序排序（`t` 为 i64、`NodeId` 为 `CanonStr` UTF-8 字节序），记 `K = [(t_0,P_0,T_0), …, (t_{m-1},P_{m-1},T_{m-1})]`。
> 排序键混用（`Num` vs 字节序）会让 `n10 < n2` 分叉 → R-P3-10；本键一次写死，单测锁死（T-P3-17/DH-P3-08）。

### 6.2 `pose(C, t) -> (P, T)` 分支（唯一，orthogonal）

| 情形 | 结果 |
|---|---|
| `m = 0`（无有效关键帧） | 相机自身 base pose：`P=(x,y,z)`、`T=(tx,ty,tz)` |
| `m ≥ 1 ∧ t ≤ t_0` | `K[0]` 的姿态（左端 hold） |
| `m ≥ 1 ∧ t ≥ t_{m-1}` | `K[m-1]` 的姿态（右端 hold） |
| 其余（`t_0 < t < t_{m-1}`） | `k_lo = 满足 t_k ≤ t 的最后一个`；`k_hi = 满足 t_k > t 的第一个`；对 6 个坐标**各自**：`v = v_lo + div_euclid((v_hi − v_lo) · (t − t_lo), (t_hi − t_lo))` |

- 时间基：`t` = i64 毫秒（绝对时刻）；`t ≥ 0`（`--at` 负值 → `ERR_PARAM_TYPE`）；不做单位换算、**不读任何时钟**。
- **整除口径**：`i128::div_euclid`（商向 −∞ 取整），余数丢弃；**逐坐标独立**取整。
- 分母 `t_hi − t_lo > 0` 恒成立（由 `k_lo`/`k_hi` 定义保证）→ **不存在除零**。
- **溢出**：全程 `i128` + `checked_sub`/`checked_mul`/`checked_add`；中间溢出或最终 `i64::try_from` 失败 → `EVAL_ERROR`（状态零变更）。
- 值域示例（docs/51 FV-P3-17 锁死）：`v_lo=−7, v_hi=7, t_lo=0, t_hi=3, t=1` → `−7 + div_euclid(14,3) = −7 + 4 = −3`；`v_lo=7, v_hi=−7` → `7 + div_euclid(−14,3) = 7 + (−5) = 2`。
- 单调性**不参与求值**（仅 SQ-07 约束作者）；即使 `t` 非严格递增，因排序键确定，结果仍确定。

### 6.3 视野锥判定（唯一判定源，乘性、无除法）

对姿态 `(P,T)`、深度上限 `far`、半宽 `half_span` 与点 `Q`（全 `i128`）：

1. `Δ = T − P`；`a = argmax|Δ|`（平局 `x→y→z`）；若 `|Δ_a| == 0` → **退化**（调用方返回 `EVAL_ERROR`，检查面报 `degenerate_pose`）。
2. `s = sign(Δ_a) ∈ {+1,−1}`；`d = (Q_a − P_a) · s`。
3. **可见** ⇔ `0 ≤ d ≤ far` ∧ 对另外两轴 `b,c`：`|Q_b − P_b| · far ≤ half_span · d` ∧ `|Q_c − P_c| · far ≤ half_span · d`。

- 只有乘加与比较：**无除法、无浮点、无三角函数**；`checked_mul` 溢出（理论不可达）→ `EVAL_ERROR`。
- **Box 代表点**：`center(Box) = (x + (sx>>1), y + (sy>>1), z + (sz>>1))`（`>>1` 向下取整，与 P2 `Goal` 中心 `sx>>1` 同口径；`i128` 计算，防 `i64` 溢出，docs/45 C-05）。
- **可见对象集合**：仅 `Box` 节点，取 `center` 满足 §6.3 者，`NodeId` 字节序升序 → `visible: Vec<NodeId>`。

---

## 七、帧 / 序列哈希（独立哈希域，世界哈希公式零改动）

### 7.1 域分隔串（裸拼、无长度前缀）—— **裁决 A-52-01（长度注释笔误）**

```rust
pub const FRAME_DOMAIN_SEP: &[u8] = b"VIBELOOM_FRAME_V1"; // 17 字节
pub const SEQ_DOMAIN_SEP:   &[u8] = b"VIBELOOM_SEQ_V1";   // 15 字节
```

- **裁决**：以**字节串字面量**为唯一编码依据——`VIBELOOM_FRAME_V1` 为 **17B**、`VIBELOOM_SEQ_V1` 为 **15B**（与 `DOMAIN_SEP = b"VIBELOOM_LOGIC_V1"` 的 17B 同一口径）。docs/51 §3.2 注释中的 `18B` / `16B` 系**笔误**，不构成编码参数（无长度前缀写入）。
- hex 锁定（测试常量）：`FRAME_DOMAIN_SEP = 564942454c4f4f4d5f4652414d455f5631`；`SEQ_DOMAIN_SEP = 564942454c4f4f4d5f5345515f5631`。
- 单测断言 `.len() == 17` / `.len() == 15`（T-P3-22 子断言）。

### 7.2 公式（写死）

```
frame_hash = SHA256( FRAME_DOMAIN_SEP(17B)
                     ‖ schema_version:LeU32(4B)
                     ‖ postcard(FrameProjection) )

seq_hash   = SHA256( SEQ_DOMAIN_SEP(15B)
                     ‖ schema_version:LeU32(4B)
                     ‖ frames:LeU32(4B)
                     ‖ frame_hash[0](32B) ‖ … ‖ frame_hash[n-1](32B) )
```

### 7.3 `FrameProjection`（字段声明序 = 编码序，**不含** index/路径/时间戳）

| 序 | 字段 | 类型 | 编码 | 字节 |
|---|---|---|---|---|
| 1 | `compositor` | `CanonStr` | `LeU32` 长度 + UTF-8 裸字节 | 4+n |
| 2 | `t` | `LeI64` | 定长 LE | 8 |
| 3 | `width` | `LeI64` | 定长 LE | 8 |
| 4 | `height` | `LeI64` | 定长 LE | 8 |
| 5 | `camera` | `CanonStr` | `LeU32` 长度 + UTF-8 裸字节 | 4+n |
| 6 | `eye` | `[LeI64;3]` | 定长数组，**不写长度** | 24 |
| 7 | `target` | `[LeI64;3]` | 定长数组，**不写长度** | 24 |
| 8 | `axis` | `LeU32` | 定长 LE | 4 |
| 9 | `visible` | `Vec<CanonStr>` | postcard varint 长度 + 逐项 `CanonStr` | 1+Σ(4+n) |
| 10 | `source_hash` | `LogicalHash` | 裸 32B | 32 |

- **`frame_hash` 不含**：`frame_index`、序列位置、导出顺序、`--out` 路径、文件字节数、时间戳（A-P3-07）→ 同一世界同一时刻的帧哈希在单帧采样 / 序列导出 / 两次独立进程**必然相同**。
- 帧内含 `source_hash = world.hash()`（求值瞬间的既存 `World.logical_hash`）→ 帧哈希隐式锁定世界状态（改任一参数/边/tick 必变帧哈希）。
- **世界哈希零改动**：`DOMAIN_SEP = b"VIBELOOM_LOGIC_V1"`、`SHA256(DOMAIN_SEP ‖ sv:LeU32 ‖ postcard(LogicalStateProjection))`、`LogicalStateProjection` 6 字段、`postcard` 混合编码口径**逐字节不变**（`check_projection_whitelist.sh` 仍须通过）。
- **域不相通**：逻辑哈希 / 帧哈希 / 序列哈希三者**不可互换、不可比较、不可互推**；字段名互斥（`hash` vs `frame_hash` vs `seq_hash`）。

---

## 八、`schema_version` v3 决策（支持集 1 → 2 → 3）

| 项 | 结论 |
|---|---|
| 支持版本集合 | **`{1, 2, 3}`**（`SCHEMA_VERSION_SUPPORTED: [u32; 3] = [1,2,3]`）；其他值 → `ERR_SCHEMA_VERSION_UNSUPPORTED`（disc 17，exit 2） |
| `init` 默认 | `vloom init` → **3**（`DEFAULT_SCHEMA_VERSION = 3`）；`--schema-version 1|2|3` 可选；其他值 → `ERR_SCHEMA_INVALID`（exit 2），不创建目录 |
| `Contract::open` 隐式内存 World | `World::new(DEFAULT_SCHEMA_VERSION=3, seed)`，不落盘 |
| 节点准入（**裁决 A-52-02：单调版本阶**） | `txn::validate_command` 的 `NodeAdd`：`world.schema_version < kind.min_schema_version()` → `ERR_SCHEMA_VERSION_UNSUPPORTED`（状态零变更、不入队）。即：sv=1 拒 5..11；sv=2 拒 9..11；**sv=3 允许 0..11（含 P2 节点）** |
| 加载校验（三档） | `check_schema_version(sv, kinds)`：`sv ∉ {1,2,3}` → 拒；`sv==1 ∧ 任一 is_p2或is_p3` → 拒；`sv==2 ∧ 任一 is_p3` → 拒 |
| `snapshot restore` | payload `sv` 必须**等于**当前 `world.schema_version` 且 ∈ {1,2,3}；**先校验后替换**（既有 `restore` 先比较 `payload.schema_version != world.schema_version` 再 `check_schema_version`，顺序不变）→ 原 World 字节不变 |
| 迁移 | **本轮无 `migrate`**、无跨版本 restore、不隐式升级（沿用 X-10） |
| 投影 / 快照 / 编码 | **零改动**（10 项逐条确认见 docs/53 §七）；P3 节点复用 `kind(LeU32 9..11) + params + inputs` → 编码天然成立 |
| 世界哈希 | `schema_version` 已在哈希前缀 → 同一图在 sv=2 与 sv=3 下哈希必然不同（**版本即域**），无需新公式 |
| 旧 golden 影响 | `GH-01~06`、`GH-E1/E2`、`GH-P2-01~04` **值不变**，但需**显式** `--schema-version 1|2` 复现；`init`（无参）空世界哈希由 **GH-02 变为新增 `GH-P3-00`** → 已登记口径变更，须同步 docs/28 `M-01'`（见 docs/55 §六） |
| 新增错误码 / 命令 / 事件 | **全部零新增**（disc 16 占位仍不复用，最大 disc 仍 17） |

> 设卡点（后端逐点实现）：① `init` 参数解析（`{1,2,3}`）；② `Contract::open`/`SnapshotStore::load_world`/`World::from_payload`；③ `txn::validate_command(NodeAdd)`；④ `SnapshotStore::restore`（顺序：版本相等 → 集合 → 节点档）。缺一即有绕过面。

---

## 九、`verify --scenario p3-timeline-video`（场景契约摘要，细节见 docs/54 §六）

**性质**：自包含确定性场景，独立临时目录 `std::env::temp_dir()/vloom_verify_p3_<pid>_timeline`，不读不写 `--world`，结束（无论成败）清理；全程走契约面（非 CLI 子进程）。

**场景图**（7 节点，`init(sv=3, seed=0)`）：`n1 Box(0,0,0,1000,1000,200)`、`n2 Actor(200,800,500,500,200)`、`n3 Goal(300,300,200,400,400,100,3)`、`n4 Camera(2000,500,1200,500,500,200,4000,3000)`、`n5 Keyframe(t=0,2000,500,1200,500,500,200)`、`n6 Keyframe(t=200,2000,2400,1200,500,2400,200)`、`n7 Compositor(640,360,3,0,100)`；边 `l1: n4.out→n5.camera`、`l2: n4.out→n6.camera`、`l3: n4.out→n7.camera`。

**逐帧期望（已按 §6.2/§6.3 手算核对，后端须先手算再实现）**：

| 帧 `i` | `t_i` | `eye` | `target` | `axis` | `visible` | 依据 |
|---|---|---|---|---|---|---|
| 0 | 0 | (2000,500,1200) | (500,500,200) | 0 | `["n1"]` | 等于 `n5`；`d=1500 ≤ 4000`；`\|Δy\|·far=0`；`\|Δz\|·far=1100·4000=4.4e6 ≤ 3000·1500=4.5e6` |
| 1 | 100 | (2000,1450,1200) | (500,1450,200) | 0 | `["n1"]` | `y=500+div_euclid(1900·100,200)=1450`；`\|Δy\|·far=950·4000=3.8e6 ≤ 4.5e6`；`\|Δz\|·far=1100·4000=4.4e6 ≤ 4.5e6` |
| 2 | 200 | (2000,2400,1200) | (500,2400,200) | 0 | `[]` | 等于 `n6`；`\|Δy\|·far=1900·4000=7.6e6 > 4.5e6` → 不可见 |

**16 步断言**：① init → `hash == GH-P3-00`、sv=3；② 7×`NodeAdd`（n1→n7）→ PENDING；③ `step 1`（tick=1）7 节点应用、无规则步进、记 `H0`；④ 3×`Link`(l1/l2/l3) → PENDING；⑤ `step 1`（tick=2）3 边应用、记 `H1`（`H1≠H0`）；⑥ `snapshot save("p3-base")` → `S0.hash == H1`；⑦ 取基线向量 `B`（7 项）；⑧ `export(n7)` → `frames==3`、`frame_hashes==[GH-P3-01,02,03]`、`seq_hash==GH-P3-04`、`source_hash==H1`；⑨ 比对 `B` 七项全等；⑩ 二次独立 `export`（不同 `--out`）→ 两文件字节相同、哈希同；⑪ `frame(at=0/100/200)` → `frame_hash == GH-P3-01/02/03` 且与 ⑧ 逐项相等，`eye/target/axis/visible` 与上表一致，`B` 不变；⑫ `frame(at=250)` → `FRAME_OK`、姿态 == `n6`（右端夹取）、`B` 不变；⑬ `validate` → **恰 11 条**，序列 `V01∪P2∪P3`，全 PASS；⑭ 负数：`set-param(n5,t=400)` → `step 1`（tick=3）→ `validate` FAIL 集合**恰为** `{keyframe_monotonic: "non_monotonic:n4:n6"}`，其余 10 条 PASS；⑮ `restore(S0)` → `hash==H1`，再 `export(n7)` → 帧哈希/序列哈希与 ⑧ 相同（DH-01 在时间轴域成立）；⑯ 清理临时目录。

> 场景内**不**断言世界哈希绝对值（`H0/H1` 只做关系断言）；绝对锚定由 `frame_hash` 内的 `source_hash` 间接锁定。

---

## 十、黄金值 `GH-P3-00~04`（禁止预填，规程见 docs/55 §六）

| 黄金值 | 定义（独立脚本输入） | 用途 |
|---|---|---|
| `GH-P3-00` | 空 World、`sv=3`、`rng=0`、`tick=0`、`eval_mode=Edit`、无节点/边/pending（`init` 默认） | 场景步 1；docs/28 `M-01'` |
| `GH-P3-01` | 场景 `H1` 状态下 `frame(compositor=n7, at=0)` 的 `frame_hash` | 场景步 8/11/15 |
| `GH-P3-02` | 同上，`at=100` | 同上 |
| `GH-P3-03` | 同上，`at=200` | 同上 |
| `GH-P3-04` | 同上，`export(n7)` 的 `seq_hash`（3 帧） | 场景步 8/15 |

**双端规程**：`scripts/gen_gh_p3.py` 按 §七公式 + §六语义**独立自算**（先按既有公式算 `H1`，再算 3 个 `frame_hash` 与 `seq_hash`）→ Rust 侧 `insta` 快照 + 单测锁定同 5 值并回填 `verify` 常量 → 两端逐字符一致后才允许回填 docs/28（新增 `GH-P3` 表）；不一致 → 阻断，按字段 diff 定位，**禁止改公式或改常量凑值**。

---

## 十一、裁决与待确认项（提请主理人）

| 编号 | 项 | 本文取定 | 依据/影响 |
|---|---|---|---|
| **A-52-01** | `FRAME_DOMAIN_SEP` / `SEQ_DOMAIN_SEP` 字节数 | 字面量 **17B / 15B**，无长度前缀；docs/51 §3.2 的 `18B`/`16B` 注释为笔误 | 编码由字面量决定，哈希值不受注释影响；必须写进测试常量防后端按注释补长度 |
| **A-52-02** | P2 节点在 sv=3 世界是否允许 | **允许**（单调版本阶：`sv ≥ min_schema_version(kind)`）；P2 节点准入从 `!= 2` 改为 `< 2` | 场景 §九 `init(sv=3)` 后需 `Box/Actor/Goal`（n1..n3）；原 `!= 2` 实现会误拒 |
| **A-52-03** | 帧求值 crate 归属 | 独立 `vibeloom-video`（替代方案：并入 `vibeloom-eval`，迁移成本见 §2.3） | 只读审计与 `&mut` 门禁按 crate 粒度设卡 |
| **A-52-04** | `frame_hash` 是否作为 `Frame` 字段 | 是：`Frame` 为 11 字段（docs/51 §2.5 的 10 项 + `frame_hash`），`frame_hash` **不进** `FrameProjection` | 单帧采样与序列内帧可逐字段比对；`Frame::projection()` 显式排除 `frame_hash` |
| **A-52-05** | 导出文件 JSON 键序与空白 | 用 `#[derive(Serialize)]` 结构体（字段声明序 = docs/51 §3.4 键序）+ `serde_json::to_string` **紧凑单行** + 末尾恰一个 `\n`；**不受全局 `--pretty` 影响** | `serde_json::Value`（BTreeMap）会按字典序重排键，无法满足"键序固定"；结构体序列化保序 |
| **A-52-06** | CLI stdout 的 `data` 键序 | 沿用现状（`json!` → `serde_json` 字典序）；文档所列字段序为**阅读序**，非字节契约 | 避免为 P3 单独引入 `preserve_order`（会改变既有输出字节） |
| **A-52-07** | `vibeloom-video` 是否承担导出 JSON 序列化 | 否：`vibeloom-video` 只产 `FrameSequence`；JSON 结构体与序列化放 `vibeloom-contract::frame` | 保持领域 crate 无 `serde_json` 依赖 |
| **A-52-08** | `render.rs` / `EvalMode::Render` | 零改动、零使用；帧求值不触碰 `eval_mode` | docs/51 §3.1-7/8（IV-P3-08） |
