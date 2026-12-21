<div align="center">

**简体中文** ｜ [English](README.en.md)

# VibeLoom · 织界

**为 Vibecoding 原生设计的确定性创作底座 · 为 2D / 3D 创作而生**

*VibeLoom — a deterministic creative world loom for vibecoding*

[![License](https://img.shields.io/badge/License-Apache%202.0-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-1.75%2B%20%7C%20edition%202021-orange.svg)](https://www.rust-lang.org/)
[![Version](https://img.shields.io/badge/version-v0.3.0-22D3EE.svg)](https://github.com/dgcrxs/VibeLoom-Engine/releases/tag/v0.3.0)
[![Docs](https://img.shields.io/badge/docs-60%20%E4%BB%BD-818CF8.svg)](docs/00-交付总报告.md)
[![CI](https://github.com/dgcrxs/VibeLoom-Engine/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/dgcrxs/VibeLoom-Engine/actions/workflows/ci.yml)

</div>

---

## 目录

- [VibeLoom 是什么](#vibeloom-是什么)
- [为 AI 创作而生的设计](#为-ai-创作而生的设计)
- [当前状态 v0.3.0-P3（时间轴与视频求值）](#当前状态-v030-p3时间轴与视频求值)
- [当前状态 v0.2.0-P2（建模 + 游戏最小交叉切片）](#当前状态-v020-p2建模--游戏最小交叉切片)
- [当前状态 v0.1.0 内核 MVP](#当前状态-v010-内核-mvp)
- [架构总览](#架构总览)
- [快速开始](#快速开始)
- [60 秒体验确定性](#60-秒体验确定性)
- [CLI 命令速查](#cli-命令速查)
- [确定性口径与黄金值](#确定性口径与黄金值)
- [质量与安全门禁](#质量与安全门禁)
- [项目结构](#项目结构)
- [文档导航](#文档导航)
- [路线图](#路线图)
- [许可证](#许可证)

---

## VibeLoom 是什么

**VibeLoom（织界）** 是一个为 Vibecoding 原生设计的确定性创作底座，为 2D / 3D 创作而生。

Loom 是「织机」——把建模、游戏、视频、Agent 操作**编织成同一张可执行创作图**；经纬线对应事务、因果、快照与回退；Vibe 前缀标明它专为 Vibecoding 设计。

> 游戏、建模、视频不再是三套互相独立的子系统，而是**同一张可执行创作图上的不同求值模式**——共享同一套事务、快照、查询、验证与跨域断言。

**三层架构**：

| 层 | 职责 | 本轮状态 |
|---|---|---|
| **内核底座（L1）** | 状态主权、事务、统一求值器、快照回放、逻辑哈希、窄 ABI | ✅ v0.3.0 已实现（Rust） |
| **Agent 契约面（L2）** | 命令 / 查询 / 验证 / 快照回放四面窄契约 + 命令预算 + 因果审计 | ✅ 极简实现 |
| **三端外壳（L3）** | Web 无限画布 / 蓝图、CLI（`vloom`）、桌面端 | 🔄 CLI 已交付；Web 画布/桌面为设计储备 |

---

## 为 AI 创作而生的设计

- **确定性是契约，不是「尽量一致」**：相同状态 + 相同输入 ⇒ **相同逻辑哈希**（SHA-256）；模拟路径禁读壁钟；RNG 可精确回退。
- **状态主权在 Rust**：所有状态归 World 持有，Rust 所有权 / 类型系统 / `Result` 强制处理构成编译期验证闸门，把 Agent 生成的错误代码拦截在运行之前；C 仅通过窄 ABI 承担驱动与性能执行（不持有状态，预留）。
- **Agent 原生·领域无关的统一图**：节点带类型、参数、显式输入依赖与输出结果；建模 / 游戏 / 视频 / 2D / 3D 领域节点都是这张图上的内建节点类型。
- **四模块 Agent 契约面**：命令面（纯数据命令 + schema 校验 + 预算限流）、查询面（只读，零可变引用）、验证面（纯函数不变量断言）、快照回放面（原子 restore + 同哈希回放）。
- **不可变证据链**：只追加事件日志 + `chain_hash` 防篡改 + `audit` 因果审计，可回答「为什么世界变成这样」。
- **可逆创作**：任意事务节点可回退；快照覆盖完整状态（图 / RNG / tick / 待处理命令队列）。
- **逻辑层 / 布局层分离**：节点坐标、视口缩放不进逻辑哈希（布局由外壳私有），缩放摆放永不改变哈希。

---

## 当前状态 v0.3.0-P3（时间轴与视频求值）

> 已在 v0.2.0 内核上追加 P3 切片；v0.1.0 / v0.2.0 的全部口径（`DOMAIN_SEP` / 投影 / 快照容器 / 编码 / 黄金值 `GH-01~06`、`GH-P2-01~04`）保持不变。
> 详细回填与实测见 [docs/59-P3发布说明-v0.3.0](docs/59-P3发布说明-v0.3.0.md)。

### P3 增量（v0.3.0）

- 新增领域 crate `vibeloom-video`（**第 8 个 workspace 成员**）：时间轴绑定 / 关键帧插值 / 相机姿态 / 视野锥 / 帧求值 / 序列导出 / 只读规则（零 `std::fs`、零 `unsafe`、零浮点、零壁钟）
- 追加 3 个节点类型（只追加判别式）：`Camera`(9) / `Keyframe`(10) / `Compositor`(11)；**错误码零新增**
- `schema_version` 支持集 `{1, 2, 3}`：`init` 默认 **3**（空世界哈希 = `GH-P3-00`）；`--schema-version 1|2` 复现 v0.1/v0.2 旧值；sv=1/2 世界加 P3 节点 → `ERR_SCHEMA_VERSION_UNSUPPORTED`
- 只读契约面 `FrameApi`（`frame_at` / `export_sequence`，全 `&self`）+ 2 个只读子命令：`frame --compositor <id> --at <t_ms>`、`export --compositor <id> --out <file>`（原子写 + 读回校验 + 路径守卫）
- **帧哈希域独立**：`frame_hash`（`VIBELOOM_FRAME_V1`,17B）与 `seq_hash`（`VIBELOOM_SEQ_V1`,15B）与世界逻辑哈希不同域，不可跨域比对
- `validate` 规则集 3 / 7 / **11**（`RULES_V01` ∪ `RULES_P2` ∪ `RULES_P3`）：新增 `camera_clear`(SQ-05) / `camera_track_clear`(SQ-06) / `keyframe_monotonic`(SQ-07) / `view_target_framed`(SQ-08)
- 新门禁：`vloom verify --scenario p3-timeline-video`（自包含 16 步、独立临时目录）、黄金值 `GH-P3-00~04` 双端锁定（`scripts/gen_gh_p3.py` ↔ Rust 测试）、`tests/qa/05_p3_timeline_video.sh`（PASS=63）
- 只读面承诺：`frame`/`export`/`validate` 全程零污染（`world.bin`/`events.log`/`hash`/`tick`/`rng`/`pending`/图结构逐项不变）
- 测试：`cargo test --workspace --locked` → **140 passed**（v0.2 基线 99 + P3 新增 41）
- **本轮不含**：真实像素渲染与视频编码（只交付结构化帧投影；`RenderFrame` 仍为占位、`EvalMode::Render` 未启用）

---

## 当前状态 v0.2.0-P2（建模 + 游戏最小交叉切片）

> 已在 v0.1.0 内核上追加 P2 切片；v0.1.0 的全部口径（`DOMAIN_SEP` / 投影 / 快照容器 / 编码 / 黄金值 GH-01~06）保持不变。
> 详细回填与实测见 [docs/46-P2黄金值与验收](docs/46-P2黄金值与验收.md)。

### P2 增量（v0.2.0）

- 新增 2 个领域 crate：`vibeloom-geom`（整数 AABB 谓词，零依赖、零浮点）与 `vibeloom-game`（步进规则 / rollout / 4 条不变量）
- 追加 4 个节点类型（只追加判别式）：`box`(5) / `actor`(6) / `move`(7) / `goal`(8)；追加错误码 `ERR_SCHEMA_VERSION_UNSUPPORTED`(17)
- `schema_version` 支持集 `{1, 2}`：`init` 默认 **2**（`--schema-version 1` 复现 v0.1 口径与 GH-01）；跨版本加载/restore 拒绝
- tick 收敛为唯一实现 `vibeloom_eval::tick_once`（pending → 规则步进（`NodeId` 升序）→ tick++ → 增量求值 → 哈希），整 tick 原子回滚
- 新增只读语义查询：`query --kind actor_state --target <actor>`、`query --kind reach --target <actor>:<goal>`（零副作用、`&self`）
- `validate` 规则集 3 → **7**（`reach_goal` / `actor_supported` / `no_penetration` / `goal_grounded`，仅当世界含 P2 节点时追加）；FAIL → `ok=false`、退出码 **4**、`detail` 词表
- 新门禁：`vloom verify --scenario p2-cross-domain`、`GH-P2-01~04` 双端锁定（`scripts/gen_gh_p2.py` + Rust 实测一致）、静态门禁 `scripts/check_p2_determinism.sh`
- 测试：`cargo test --workspace --locked` → **99 passed**（v0.1 45 + P2 54）

---

## 当前状态 v0.1.0 内核 MVP

> **本轮交付 = CLI / headless 内核**：能在 headless 下用纯参数化节点证明哈希一致的，做；需要画面、领域语义或 GUI 的，不做。

### 已实现

- Rust workspace（5 个成员 crate；v0.2.0 起 7 个；v0.3.0 起 **8 个**）：`vibeloom-world` / `vibeloom-eval` / `vibeloom-contract` / `vibeloom-abi`（骨架）/ `vloom` CLI
- 可执行创作图 World：节点（`Const` / `Add` / `Sub` / `Mul` / `Neg`）、端口、显式依赖边、拓扑排序（Kahn + 确定性队列）
- 统一求值器：**EDIT** 增量重算（依赖子图 + 受影响节点集合）、**SIM** 固定 tick（RNG 可回退、每 tick 哈希、禁读壁钟）、**RENDER** 预留 trait
- 逻辑哈希（SHA-256 + 域分隔）、postcard 定长 canonical 编码、确定性序列化
- 快照 `VLSNAP1`（临时文件 + fsync + 原子 rename）、原子 restore、回放至同哈希
- 只追加事件日志（行式 canonical JSON + `chain_hash`）、因果审计 `audit`
- 命令状态机 `PENDING → APPLIED / REJECTED / BUDGET_QUEUED`、幂等 `cmd_id`、预算限流（`256` 命令 / `10000` 成本 每 tick）
- `vloom` CLI 20 条命令、统一返回体 `{ok, code, data, error}`、16 个错误码
- 确定性 CI 门禁 `vloom verify --scenario save-step-restore`、发布冒烟脚本

### 未包含（后续路线图）

- Web 无限画布 / 蓝图编辑器、桌面端（**完整体验设计已就绪**，见 `docs/07`~`docs/13`）
- 2D / 3D 建模、游戏、视频领域节点库（`vibeloom-geom` / `vibeloom-game` / `vibeloom-video`）
- 实时渲染后端（只读观察者模式）、WASM 沙箱、原生插件 C ABI 实装
- 网络服务 / 多用户 / 鉴权 / 数据库（本轮为本地 headless CLI）

---

## 架构总览

```text
┌──────────────────────────────────────────────────────────────┐
│  L3 外壳层     Web 无限画布 / 蓝图   ·   CLI (vloom)   ·   桌面端  │
├──────────────────────────────────────────────────────────────┤
│  L2 Agent 契约面   命令 │ 查询 │ 验证 │ 快照回放   + 预算/审计     │
├──────────────────────────────────────────────────────────────┤
│  L1 内核底座   vibeloom-eval  →  vibeloom-world（状态主权）       │
│                    vibeloom-abi（窄 C ABI，预留）                 │
└──────────────────────────────────────────────────────────────┘
```

| Crate | 职责 |
|---|---|
| `vibeloom-world` | **状态主权**：World / 图 / 依赖 / RNG（SplitMix64）/ tick / 待处理命令 / 事件日志 / canonical 编码 / 逻辑哈希 / 快照 |
| `vibeloom-eval` | 统一求值器：EDIT 增量重算、SIM 固定 tick、RENDER 预留（只读观察者） |
| `vibeloom-contract` | Agent 契约面四面 + 命令预算限流 + 幂等 + 只读查询 / 验证 / 快照回放 |
| `vibeloom-abi` | 版本化 C 头文件 + ABI 版本校验（本轮仅骨架，C 不持有状态） |
| `vloom` | CLI 二进制：一条命令 = 一次契约调用 |

---

## 快速开始

**环境要求**：Rust 1.75+（edition 2021）；Linux / macOS headless；无 GUI 依赖。

```bash
git clone https://github.com/dgcrxs/VibeLoom-Engine.git
cd VibeLoom-Engine

# 构建（release）
cargo build --release

# 全量测试（预期 140 passed, 0 failed）
cargo test --workspace --locked

# 版本
./target/release/vloom --version    # vloom 0.3.0

# 可选：安装到 PATH
cargo install --path cli/vloom --locked
```

---

## 60 秒体验确定性

```bash
export VLOOM=./target/release/vloom
export WORLD="$(mktemp -d)"

# 1) 初始化空 World —— 用 v0.1 口径（sv=1）复现 GH-01
#    注：v0.3.0 起 init 默认 schema_version=3（空 World 哈希 = GH-P3-00）；
#        --schema-version 2 可复现 GH-02 = 0x19e525c1f2bcf1df50ab4a4af40180b0609e97465215af2a38b46bda77a3b984
$VLOOM --world "$WORLD" init --schema-version 1
# → 0xefa0a4dcb4efa7160a16b95752972d41be77b0eae07deb0e8d5e7861d03393d1

# 2) 提交纯数据命令（入队 PENDING，下一 tick 生效）
$VLOOM --world "$WORLD" node add --type const --params value=5
$VLOOM --world "$WORLD" step --ticks 1
# → final_hash = GH-04 = 0xfc4f7d7b00553235f3a5fb2bddf69e9f045b26e6f2e3c43713f882028e921782

# 3) 只读查询 / 逻辑哈希
$VLOOM --world "$WORLD" hash
$VLOOM --world "$WORLD" query --kind result --target n1

# 4) 快照 → 推进 → 原子恢复 → 再推进 → 哈希一致
$VLOOM --world "$WORLD" snapshot save --tag base     # → s1-base
$VLOOM --world "$WORLD" step --ticks 2
$VLOOM --world "$WORLD" snapshot restore --id s1-base
$VLOOM --world "$WORLD" step --ticks 2

# 5) CI 确定性硬门禁：save → step N → restore → step N 逐 tick 哈希完全一致
$VLOOM --world "$WORLD" verify --scenario save-step-restore
# → {"code":"REPLAY_MATCH","data":{"passed":true,...}}
```

发布冒烟 / CI 硬门禁一行命令：

```bash
bash scripts/release_smoke.sh ./target/release/vloom
# → GATE_PASS (GH-01/GH-02/GH-04 + GH-P2-01..04 + GH-P3-00..04 matched, validate OK, verify all scenarios passed, zero side-effect)
```

---

## CLI 命令速查

全局选项：`--world <DIR>`（工作区目录）、`--json`（默认）/ `--pretty`、`--seed <U64>`、`--budget <N>`（≤ 256）。

| 命令 | 作用 |
|---|---|
| `init` | 初始化空 World |
| `node add --type <T> --params k=v` | 添加节点（`const` / `add` / `sub` / `mul` / `neg`），入队 |
| `node list [--type <T>]` | 列出节点（只读） |
| `node remove --id <ID>` | 删除节点，入队 |
| `node set-param --id <ID> --param k=v` | 修改参数，入队；返回 `affected_nodes` |
| `link --from <N> --to <N> --input <PORT>` | 建立显式依赖边，入队；成环拒绝 |
| `unlink` | 移除依赖边，入队 |
| `graph` | 查看图结构（只读） |
| `eval` | EDIT 增量求值 |
| `step --ticks <N>` | SIM 推进 N tick（`N∈[1,5000]`，`ticks×2` 计入预算成本） |
| `query --kind <KIND> --target <NODE>` | 只读查询节点状态 / 结果；`KIND` 含 `result` / `actor_state`（`--target <actor>`）/ `reach`（`--target <actor>:<goal>`） |
| `hash` | 输出当前逻辑哈希（只读） |
| `validate [--rule acyclic]` | 纯函数不变量验证（只读）；规则集 3 / 7 / **11** 条（纯 v0.1 3 条；含 P2 节点 +4 → 7 条；含 P3 节点 +4（`camera_clear` / `camera_track_clear` / `keyframe_monotonic` / `view_target_framed`）→ 最多 11 条）；FAIL → 退出码 **4** |
| `events --since <SEQ> --limit <N>` | 查看因果事件日志（只读） |
| `audit --node <NODE>` / `--hash <H>` | 因果审计（只读） |
| `snapshot save --tag <T>` / `list` / `restore --id <ID>` | 快照保存 / 列表 / 原子恢复 |
| `replay --commands <FILE> --to-hash <H>` | 命令序列回放（只读副本） |
| `frame --compositor <id> --at <t_ms>` | P3：只读帧采样（`t ≥ 0`）；返回帧投影 e.g. `eye/target/axis/visible` + 独立域 `frame_hash` |
| `export --compositor <id> --out <file>` | P3：只读序列导出（原子写 + 读回校验 + 路径守卫）；返回 `seq_hash` |
| `verify --scenario save-step-restore` / `p2-cross-domain` / `p3-timeline-video` | CI 确定性门禁（自包含临时目录，不触碰 `--world`） |

**返回体**：`{"ok": bool, "code": string, "data": object|null, "error": string|null}`；退出码 `0` 成功 / `1` `EVAL_ERROR`（含溢出，整 tick 原子回滚）/ `2` 用法与 schema（含 `ERR_SCHEMA_VERSION_UNSUPPORTED`）/ `3` 预算 / `4` `validate` FAIL / `5` restore 失败 / `6` 确定性门禁失败等。

---

## 确定性口径与黄金值

```text
logical_hash = SHA256(
    DOMAIN_SEP("VIBELOOM_LOGIC_V1", 17B)
  ‖ schema_version : LeU32(4B)
  ‖ postcard(logical_state_projection)
)
```

- **进哈希（逻辑层）**：节点身份 / 类型 / 参数 / 显式依赖 / 边 / 求值模式 / `rng_state` / `tick` / 待处理命令队列
- **不进哈希（布局层）**：节点坐标、视口 pan/zoom、分组、注释、选中态（外壳私有）
- **编码口径**：标量定长小端（LE）+ 容器长度 postcard varint；逻辑层**禁用浮点**（参数 `i64`、中间 `i128`、溢出即 `Err`）；RNG 为 SplitMix64（单 `u64` 状态，纳入快照可精确回退）

**黄金值基线**（除行内注明者外为 `schema_version = 1`，CI 独立复核基线）：

| ID | 场景 | logical_hash |
|---|---|---|
| GH-01 | 空 World | `0xefa0a4dcb4efa7160a16b95752972d41be77b0eae07deb0e8d5e7861d03393d1` |
| GH-02 | 空 World，`schema_version = 2` | `0x19e525c1f2bcf1df50ab4a4af40180b0609e97465215af2a38b46bda77a3b984` |
| GH-03 | 单 `Const n1 = 5` | `0x8cd673c89d6c8caa3cdb4277845ebda28fa244faebe47496afa8b47a9f74c9c2` |
| GH-04 | GH-03 且 `tick = 1` | `0xfc4f7d7b00553235f3a5fb2bddf69e9f045b26e6f2e3c43713f882028e921782` |
| GH-05 | GH-03 且 `rng_state = 7` | `0x2332d5af08a00d1525c280bbab1f60974e346a6d9615d22f3d8ce9ca982513bf` |
| GH-06 | GH-03 且 `eval_mode = SIM` | `0x7a98ffab3aeb4f00e0b68c832d1bd738ad682633378ffed879bd850a81c1576b` |

**P2 黄金值**（`schema_version = 2`，`GH-P2-01~04` 双端锁定：`scripts/gen_gh_p2.py` ↔ `golden_p2.rs`，详见 [docs/46](docs/46-P2黄金值与验收.md)）：

| ID | 场景 | logical_hash |
|---|---|---|
| GH-P2-01 | 2 Box + Actor + MoveRule + Goal（无边），tick 1 | `0x8d95600ec253bd7f4b4baaae3bbdf951346039b8346a0cd3f2713730e0393e06` |
| GH-P2-02 | 同上，`n3` 落位 (1000,500,400)，边 `n3.out → n4.actor`，tick 2 | `0x8b4bb1f3fbb87636b6e69e91293728242fd0daefc05806b852d942709c71ea56` |
| GH-P2-03 | 同上，`n3` (1500,500,400)，tick 3 | `0x291427c9dbcbc20b460a6418163b687c979d8f7cab55818be11407574164d15c` |
| GH-P2-04 | 同上，`n2.z=300`、`n3` (2000,500,700)，tick 4 | `0x482a5bd880700dff6825d9d2399b29cda342a9155cde7b57f3a8df21568a78b5` |

**P3 帧/序列哈希**（`schema_version = 3`，**独立哈希域**，与世界逻辑哈希不可混比）：

```text
frame_hash = SHA256( DOMAIN_SEP("VIBELOOM_FRAME_V1", 17B) ‖ postcard(frame_projection) )
seq_hash   = SHA256( DOMAIN_SEP("VIBELOOM_SEQ_V1",   15B) ‖ postcard(sequence_projection) )
```

| ID | 场景 | 值 |
|---|---|---|
| GH-P3-00 | 空 World、`sv=3`、`rng=0`、`tick=0`（`init` 默认） | `0x316c5569c013dfe16bddf5ce78017ce0e305cdf2874441ab639eb803371c7274` |
| GH-P3-01 | `frame(n7, at=0)` 的 `frame_hash` | `0xe1b31edfc6f6d83e66819a2a05a89e1ab055cb9352c54c139dde8b8bd610bf9c` |
| GH-P3-02 | `at=100` | `0x67df99196c1c2a70bb527e54ac5a0a3787f4df6541fa4792df523406d8bd75ae` |
| GH-P3-03 | `at=200` | `0xf56d8f5487e19270903902eb0f4c6f2a21b9dc73bf52cf3af892dfceb11f58b5` |
| GH-P3-04 | `export(n7)` 的 `seq_hash`（3 帧） | `0xc8c6d5fc55683d954508bc08a6322b2453f98580d5024b79549470f2a04fffee` |

> `GH-P3-00~04` 双端锁定（`scripts/gen_gh_p3.py` ↔ Rust 测试），详见 [docs/56](docs/56-P3黄金值与验收.md)。CLI 分次提交用于 `link` 的 `CmdId` 顺序差异见 docs/56 偏差 D-04（自包含 `verify` 才锚定绝对黄金值）。

---

## 质量与安全门禁

| 门禁 | 结论 | 证据 |
|---|---|---|
| 全量测试 | ✅ 140 passed / 0 failed（v0.1 45 + P2 54 + P3 41） | `cargo test --workspace --locked` |
| 确定性验收 DH-01~07 | ✅ 全部满足 | 见 [docs/32](docs/32-测试用例与执行结果.md)、[docs/33](docs/33-质量门禁结论.md) |
| 质量门禁 | 🟢 放行 | [docs/33-质量门禁结论.md](docs/33-质量门禁结论.md) |
| 上线安全门禁 | 🟢 放行 | [docs/35-上线安全门禁.md](docs/35-上线安全门禁.md) |
| 发布冒烟 | ✅ GATE_PASS | `bash scripts/release_smoke.sh` |
| P2 质量门禁（docs/47） | 🟢 放行（0 阻塞） | [docs/47-P2质量门禁结论.md](docs/47-P2质量门禁结论.md) |
| P2 安全复验（docs/48） | 🟢 放行（0 阻塞） | [docs/48-P2安全复验.md](docs/48-P2安全复验.md) |
| P2 确定性门禁 | ✅ `verify --scenario p2-cross-domain` passed | `GH-P2-01~04` 双端一致；`bash tests/qa/04_p2_crossdomain.sh` → PASS=45 |
| P3 质量门禁（docs/57） | 🟢 放行（0 阻塞，3 非阻塞） | [docs/57-P3质量门禁结论.md](docs/57-P3质量门禁结论.md) |
| P3 安全复验（docs/58） | 🟢 放行（0 阻塞，3 观察） | [docs/58-P3安全复验.md](docs/58-P3安全复验.md) |
| P3 确定性门禁 | ✅ `verify --scenario p3-timeline-video` → `passed=true`、`rules=11`、`seq_hash=GH-P3-04` | `GH-P3-00~04` 双端一致；`bash tests/qa/05_p3_timeline_video.sh` → PASS=63 |

> 严格模式下发现并闭环的缺陷：多边 DAG 误判成环（BUG-QA-001）、`--budget` 绕过 256 钳制（SEC-01）、`step` 未计 ticks 成本（SEC-02）、`chain_hash` 漏覆盖字段（SEC-03）、快照 id 路径穿越（SEC-04）——均已修复并回归。

---

## 项目结构

```text
VibeLoom-Engine/
├── engine/
│   ├── vibeloom-geom/       # P2：整数 AABB 谓词（零依赖、零浮点）
│   ├── vibeloom-game/       # P2：规则步进 / rollout / 4 条不变量
│   ├── vibeloom-video/      # P3：时间轴 / 关键帧插值 / 视野锥 / 帧求值 / 序列导出 / SQ-05~08（只读、零文件 IO）
│   ├── vibeloom-world/      # 状态主权：图 / 哈希 / 快照 / 事件日志 / RNG
│   ├── vibeloom-eval/       # 统一求值器：EDIT / SIM / RENDER(预留)
│   ├── vibeloom-contract/   # Agent 契约面四面 + 预算限流 + 语义查询 + FrameApi(frame/export)
│   └── vibeloom-abi/        # 窄 C ABI 骨架（预留）
├── cli/vloom/               # vloom 命令行（22 条命令）
├── docs/                    # 60 份交付文档（00~59）
├── scripts/                 # release_smoke.sh / backup_world.sh / check_p2_determinism.sh / check_no_mut_world.sh / check_projection_whitelist.sh / gen_gh_p2.py / gen_gh_p3.py
├── tests/qa/                # QA 独立回归脚本与探针
├── web/ · desktop/          # 后续外壳占位（设计储备见 docs/07~13）
├── .github/workflows/ci.yml # CI 门禁（cargo test + build + smoke）
├── Cargo.toml / Cargo.lock
└── LICENSE                  # Apache-2.0
```

---

## 文档导航

- **总览**：[交付总报告](docs/00-交付总报告.md) · [项目上下文](docs/01-项目上下文.md) · [需求规格](docs/02-需求规格.md) · [PRD](docs/03-PRD.md) · [MVP 范围](docs/04-MVP范围.md) · [验收标准](docs/06-验收标准.md)
- **产品设计（画布 / 蓝图储备）**：[信息架构](docs/07-信息架构.md) · [用户流程](docs/08-用户流程.md) · [线框与交互](docs/09-线框与交互说明.md) · [UI 风格与设计令牌](docs/10-UI风格与设计令牌.md) · [组件清单](docs/11-组件清单.md) · [微文案](docs/12-微文案.md) · [设计评审](docs/13-设计评审.md)
- **架构与数据**：[技术栈选型](docs/14-技术栈选型.md) · [整体架构](docs/15-整体架构方案.md) · [目录结构](docs/16-目录结构.md) · [状态实体建模](docs/21-内核状态实体建模.md) · [核心数据结构](docs/22-核心数据结构定义.md) · [状态枚举与状态机](docs/23-状态枚举与状态机.md)
- **接口契约**：[接口契约](docs/26-接口契约.md) · [JSON Schema](docs/27-契约JSON-Schema.md) · [Mock 与黄金值](docs/28-接口Mock与黄金值.md)
- **实现与质量**：[内核启动与验证](docs/30-内核启动与验证.md) · [测试计划](docs/31-测试计划.md) · [测试用例与执行结果](docs/32-测试用例与执行结果.md) · [质量门禁结论](docs/33-质量门禁结论.md) · [安全审计报告](docs/34-安全审计报告.md) · [上线安全门禁](docs/35-上线安全门禁.md)
- **发布与运维**：[发布说明 v0.3.0](docs/59-P3发布说明-v0.3.0.md) · [发布说明 v0.2.0](docs/49-P2发布说明-v0.2.0.md) · [发布说明 v0.1.0](docs/36-发布说明-v0.1.0.md) · [构建与分发](docs/37-构建与分发.md) · [回滚预案](docs/38-回滚预案.md) · [监控与运维手册](docs/39-监控与运维手册.md)
- **P3 切片（v0.3.0）**：[能力评估与测试任务结论](docs/50-能力评估与测试任务结论.md) · [P3 需求与验收](docs/51-P3需求与验收.md) · [P3 架构与 crate 划分](docs/52-P3架构与crate划分.md) · [P3 数据结构与枚举](docs/53-P3数据结构与枚举.md) · [P3 接口契约与 CLI](docs/54-P3接口契约与CLI.md) · [P3 测试与风险](docs/55-P3测试与风险.md) · [P3 黄金值与验收](docs/56-P3黄金值与验收.md) · [P3 质量门禁结论](docs/57-P3质量门禁结论.md) · [P3 安全复验](docs/58-P3安全复验.md) · [P3 发布说明 v0.3.0](docs/59-P3发布说明-v0.3.0.md)
- **P2 切片（v0.2.0）**：[P2 需求与验收](docs/40-P2需求与验收.md) · [P2 架构与 crate 划分](docs/41-P2架构与crate划分.md) · [P2 数据结构与枚举](docs/42-P2数据结构与枚举.md) · [P2 接口契约与 CLI](docs/43-P2接口契约与CLI.md) · [P2 测试与风险清单](docs/44-P2测试与风险清单.md) · [P2 数据模型影响与一致性](docs/45-P2数据模型影响与一致性.md) · [P2 黄金值与验收](docs/46-P2黄金值与验收.md) · [P2 质量门禁结论](docs/47-P2质量门禁结论.md) · [P2 安全复验](docs/48-P2安全复验.md) · [P2 发布说明 v0.2.0](docs/49-P2发布说明-v0.2.0.md)

---

## 路线图

| 阶段 | 内容 | 退出条件 | 状态 |
|---|---|---|---|
| **P1 无头统一内核** | World + 求值器 + 快照回放 + 极简 Agent 契约，纯参数化节点 | CI 中 `save → step N → restore → step N` 哈希完全一致 | ✅ **v0.1.0 已交付** |
| **P2 建模 + 游戏交叉切片** | 基础几何构造节点 + 碰撞/运动规则节点 | 跨域不变量在几何参数变更后仍可验证 | ✅ **v0.2.0 已交付** |
| **P3 时间轴与视频求值** | 按时间轴采样，帧求值纯函数（`Camera`/`Keyframe`/`Compositor`、`frame`/`export`、`SQ-05~08`） | 视频求值不污染模拟状态，每帧哈希稳定复现 | ✅ **v0.3.0 已交付** |
| **P4 渲染后端与节点库** | 实时渲染、复杂几何算子、合成节点 | 渲染始终保持只读观察者 | 计划 |
| **P5 三端外壳** | Web 无限画布 / 蓝图编辑器、桌面端 | 画布编排驱动内核且保持确定性 | 设计已就绪 |

> 设计原则：**先让无头内核在 CI 里证明「相同状态 + 相同输入 ⇒ 相同哈希」，再跑通第一个跨领域切片，最后铺渲染与节点库。**

---

## 许可证

本项目以 **Apache License 2.0** 发布，详见 [LICENSE](LICENSE)。
