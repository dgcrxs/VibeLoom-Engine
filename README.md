<div align="center">

**简体中文** ｜ [English](README.en.md)

# VibeLoom · 织界

**为 Vibecoding 原生设计的确定性创作底座 · 为 2D / 3D 创作而生**

*VibeLoom — a deterministic creative world loom for vibecoding*

[![License](https://img.shields.io/badge/License-Apache%202.0-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-1.75%2B%20%7C%20edition%202021-orange.svg)](https://www.rust-lang.org/)
[![Version](https://img.shields.io/badge/version-v0.3.0-22D3EE.svg)](https://github.com/dgcrxs/VibeLoom-Engine/releases/tag/v0.3.0)
[![Docs](https://img.shields.io/badge/docs-62%20%E4%BB%BD-818CF8.svg)](docs/00-交付总报告.md)
[![Tests](https://img.shields.io/badge/tests-140%20passed-brightgreen.svg)](#开发与验证)
[![Status](https://img.shields.io/badge/status-P3%20kernel%20MVP-22D3EE.svg)](#当前状态)

</div>

---

**VibeLoom（织界）** 是一个为 Vibecoding 原生设计的确定性创作底座，面向 2D / 3D 创作。它把建模、游戏、视频与 AI Agent 的操作**编织到同一张可执行创作图**上：共享同一套事务、快照、查询、验证与回放。

> **当前版本 v0.3.0**：已交付确定性无头内核、建模×游戏最小交叉切片、时间轴与视频抽象求值。
> 实时渲染、Web 画布 / 蓝图、资产管线尚未实现——本项目是**可验证的创作内核原型**，不是完整的游戏 / 建模 / 视频 / 图片引擎。

---

## 目录

- [亮点](#亮点)
- [当前状态](#当前状态)
- [架构总览](#架构总览)
- [快速开始](#快速开始)
- [体验确定性](#体验确定性)
- [CLI 速查](#cli-速查)
- [确定性口径与黄金值](#确定性口径与黄金值)
- [质量与安全](#质量与安全)
- [路线图](#路线图)
- [文档导航](#文档导航)
- [项目结构](#项目结构)
- [开发与验证](#开发与验证)
- [参与贡献](#参与贡献)
- [许可证](#许可证)

---

## 亮点

- **确定性是契约，不是「尽量一致」**：`same state + same input ⇒ same logical hash`（SHA-256）；逻辑层禁用浮点（参数 `i64`、中间 `i128`、溢出即 `Err`）；模拟不读壁钟；RNG（SplitMix64）可精确回退。
- **一张领域无关的可执行图**：节点带类型、参数、显式输入依赖与输出；当前共 **12 类节点**（算术 5 + 建模/游戏 4 + 视频 3），共享事务、快照、查询、验证与跨域不变量。
- **Agent 原生契约面**：命令面（纯数据命令 + schema + 预算限流）/ 查询面（只读，零可变引用）/ 验证面（纯函数不变量）/ 快照回放面；`{ok, code, data, error}` 统一返回体、22 条 `vloom` CLI 命令。
- **可逆、可审计**：`VLSNAP1` 快照 + 原子 restore + 同哈希回放；只追加事件日志 + `chain_hash` 防篡改 + `audit` 因果审计。
- **版本化演进**：`schema_version` 支持 1 / 2 / 3（`init` 默认 3）；枚举判别式只追加；旧黄金值可用 `--schema-version 1|2` 复现。
- **确定性门禁**：140 项测试、3 个 `verify` 场景，可在本地 / CI 直接跑；质量门禁与安全复验已放行（v0.1 / v0.2 / v0.3）。

---

## 当前状态

**v0.3.0 — P3 时间轴与视频求值（抽象帧）**

| 版本 | 交付 | 说明 |
|---|---|---|
| **v0.1.0** | 确定性统一内核 | World / 事务 / EDIT 增量 + SIM tick / 逻辑哈希 / 快照回放 / 事件链与审计 / 四面契约 / 预算 / `vloom` |
| **v0.2.0** | 建模 × 游戏最小交叉切片 | `box` / `actor` / `move` / `goal`；整数 AABB、运动/落地/阻挡、可达性与跨域不变量；`verify p2-cross-domain` |
| **v0.3.0** | 时间轴与视频抽象求值 | `camera` / `keyframe` / `compositor`；纯函数帧采样、`frame_hash` / `seq_hash`、JSON 序列导出、相机/关键帧不变量；`verify p3-timeline-video` |

**已实现**：headless 内核、CLI 契约面、快照/回放/审计、3 个 verify 门禁、8 个 Rust crate、62 份设计与验收文档。

**尚未实现（请勿误判为已有能力）**：

- 无实时渲染 / WebGPU / WebGL / 材质 / 着色器 / 粒子；
- 无 Web 无限画布 / 蓝图前端（`web/`、`desktop/` 为空；设计见 `docs/07~13`）；
- 无真实像素帧 / 图像编解码 / 视频编码（P3 的「帧」是**抽象描述**，仅可哈希、可导出 JSON）；
- 无实体网格 / B-rep / 动画 / 音频 / 物理引擎 / 资产导入导出管线。

> 完整能力评估见 [`docs/50-能力评估与测试任务结论.md`](docs/50-能力评估与测试任务结论.md)。

---

## 架构总览

```text
┌─────────────────────────────────────────────────────────────────────┐
│ L3 外壳层        Web 无限画布 / 蓝图（设计储备） · CLI (vloom) · 桌面（未实现） │
├─────────────────────────────────────────────────────────────────────┤
│ L2 Agent 契约面  命令 │ 查询 │ 验证 │ 快照回放  + 预算/限流 + 因果审计      │
├─────────────────────────────────────────────────────────────────────┤
│ L1 确定性内核    vibeloom-eval → vibeloom-world（状态主权）             │
│                  vibeloom-geom · vibeloom-game · vibeloom-video · abi │
└─────────────────────────────────────────────────────────────────────┘
```

| Crate | 职责 |
|---|---|
| `vibeloom-world` | **状态主权**：World / 图 / 依赖 / RNG / tick / 待处理命令 / 事件日志 / canonical 编码 / 逻辑哈希 / 快照 |
| `vibeloom-eval` | 统一求值器：EDIT 增量重算、SIM 固定 tick、RENDER 预留 |
| `vibeloom-geom` | 整数 AABB 几何谓词（开/闭区间、落区、上台阶） |
| `vibeloom-game` | 角色步进 / 规则 / 可达性 rollout / 跨域检查 |
| `vibeloom-video` | 时间轴插值、视野锥、纯函数帧求值、frame/seq 哈希 |
| `vibeloom-contract` | 四面契约 + 预算 + 帧/导出 API（只读） |
| `vibeloom-abi` | 窄 C ABI 骨架（预留，C 不持有状态） |
| `vloom` | CLI 二进制：一条命令 = 一次契约调用 |

---

## 快速开始

**环境要求**：Rust 1.75+（edition 2021）；Linux / macOS；无 GUI 依赖。

```bash
git clone https://github.com/dgcrxs/VibeLoom-Engine.git
cd VibeLoom-Engine

# 构建（release）
cargo build --release --locked

# 全量测试（预期 140 passed / 0 failed）
cargo test --workspace --locked

# 版本
./target/release/vloom --version    # vloom 0.3.0

# 可选：安装到 PATH
cargo install --path cli/vloom --locked
```

---

## 体验确定性

```bash
export VLOOM=./target/release/vloom
export WORLD="$(mktemp -d)"

# 1) 初始化（用 v1 schema 复现经典黄金值 GH-01）
$VLOOM init --world "$WORLD" --schema-version 1
# → logical_hash = GH-01 = 0xefa0a4dc...03393d1

# 2) 提交纯数据命令（入队 PENDING，下一 tick 生效）
$VLOOM node add --world "$WORLD" --type const --params value=5
$VLOOM step --world "$WORLD" --ticks 1
# → final_hash = GH-04 = 0xfc4f7d7b...21782

# 3) 只读查询 / 哈希
$VLOOM hash --world "$WORLD"
$VLOOM query --world "$WORLD" --kind result --target n1

# 4) 快照 → 推进 → 原子恢复 → 再推进
$VLOOM snapshot save --world "$WORLD" --tag base       # → s1-base
$VLOOM step --world "$WORLD" --ticks 2
$VLOOM snapshot restore --world "$WORLD" --id s1-base
$VLOOM step --world "$WORLD" --ticks 2

# 5) CI 确定性硬门禁：save → step N → restore → step N，逐 tick 哈希一致
$VLOOM verify --world "$WORLD" --scenario save-step-restore
# → {"code":"REPLAY_MATCH","data":{"passed":true,...}}
```

其他两个门禁场景（自包含临时目录，不污染当前 world）：

```bash
$VLOOM verify --scenario p2-cross-domain       # 平台→角色→可达性→回退改高度
$VLOOM verify --scenario p3-timeline-video     # 纯函数帧采样/导出 + 不变量 + 零污染
```

> `init` 默认 `schema_version = 3`；用 `--schema-version 1` 或 `2` 可分别复现 v0.1 / v0.2 黄金值。

---

## CLI 速查

全局选项：`--world <DIR>`、`--json`（默认）/ `--pretty`、`--seed <U64>`、`--budget <N>`（≤ 256）。

| 分组 | 命令 |
|---|---|
| 初始化 / 图编辑 | `init` · `node add/list/remove/set-param` · `link` · `unlink` · `graph` |
| 求值 / 查询 / 验证 | `eval` · `step --ticks <N>`（1..5000，ticks×2 计成本） · `query` · `hash` · `validate` · `events` · `audit` |
| 快照 / 回放 / 门禁 | `snapshot save/list/restore` · `replay` · `verify` |
| 时间轴 / 导出 | `frame --compositor <id> --at <t>` · `export --compositor <id> --out <file>` |

- 返回体：`{"ok": bool, "code": string, "data": object|null, "error": string|null}`
- 退出码：`0` 成功 / `1` 通用或求值错误 / `2` 用法与 schema / `3` 预算 / `4` 验证失败 / `5` restore 失败 / `6` 确定性门禁失败
- 节点类型（12）：`const` `add` `sub` `mul` `neg` ｜ `box` `actor` `move` `goal` ｜ `camera` `keyframe` `compositor`

---

## 确定性口径与黄金值

```text
logical_hash = SHA256(
    DOMAIN_SEP("VIBELOOM_LOGIC_V1", 17B)
  ‖ schema_version : LeU32(4B)
  ‖ postcard(logical_state_projection)
)
```

- **进哈希（逻辑层）**：节点身份 / 类型 / 参数 / 显式依赖 / 边 / 求值模式 / `rng_state` / `tick` / 待处理命令；
- **不进哈希（布局层）**：节点坐标、视口 pan/zoom、分组、注释、选中态（外壳私有，未来 Web 画布遵守）；
- **编码**：标量定长小端 + 容器长度 postcard varint；逻辑层禁浮点；
- **独立域**：`frame_hash` 用 `VIBELOOM_FRAME_V1`(17B)、`seq_hash` 用 `VIBELOOM_SEQ_V1`(15B)，与世界哈希互不相通；
- **快照**：`VLSNAP1` + 原子 rename + checksum；restore 原子，失败原状态字节不变。

| 黄金值 | 场景 | 哈希 |
|---|---|---|
| GH-01 | 空 World（sv=1） | `0xefa0a4dcb4efa7160a16b95752972d41be77b0eae07deb0e8d5e7861d03393d1` |
| GH-02 | 空 World（sv=2） | `0x19e525c1f2bcf1df50ab4a4af40180b0609e97465215af2a38b46bda77a3b984` |
| GH-04 | 单 Const n1=5 + tick=1（sv=1） | `0xfc4f7d7b00553235f3a5fb2bddf69e9f045b26e6f2e3c43713f882028e921782` |
| GH-P3-00 | 空 World（sv=3） | `0x316c5569c013dfe16bddf5ce78017ce0e305cdf2874441ab639eb803371c7274` |
| GH-P3-04 | P3 采样序列哈希 | `0xc8c6d5fc55683d954508bc08a6322b2453f98580d5024b79549470f2a04fffee` |

> 完整 GH 表（GH-01~06、GH-E1/E2、GH-P2-01~04、GH-P3-00~04）见 [`docs/28-接口Mock与黄金值.md`](docs/28-接口Mock与黄金值.md)。

---

## 质量与安全

| 门禁 | 结论 | 证据 |
|---|---|---|
| 全量测试 | ✅ **140 passed / 0 failed** | `cargo test --workspace --locked` |
| 确定性验证 | ✅ 3 个 `verify` 场景通过 | `save-step-restore` · `p2-cross-domain` · `p3-timeline-video` |
| 质量门禁 | 🟢 放行 | [`docs/33`](docs/33-质量门禁结论.md)、[`docs/47`](docs/47-P2质量门禁结论.md)、[`docs/57`](docs/57-P3质量门禁结论.md) |
| 安全复验 | 🟢 放行 | [`docs/35`](docs/35-上线安全门禁.md)、[`docs/48`](docs/48-P2安全复验.md)、[`docs/58`](docs/58-P3安全复验.md) |
| 发布冒烟 | ✅ GATE_PASS | `bash scripts/release_smoke.sh ./target/release/vloom` |
| 静态门禁 | ✅ GATE_PASS | `check_no_mut_world.sh` · `check_p2_determinism.sh` · `check_projection_whitelist.sh` |

---

## 路线图

路线图以「**核心功能设想数量**」驱动版本：`0.F.0` 表示完成第 F 个核心功能设想；`0.F.P` 为小修复；**F1~F12 全部初步完成 → 1.0.0**。详见 [`docs/61-项目开发计划-v1.0.md`](docs/61-项目开发计划-v1.0.md) 与 [`docs/60-未来开发计划补充建议.md`](docs/60-未来开发计划补充建议.md)。

| F# | 版本 | 核心功能设想 | 状态 |
|---|---|---|---|
| F1 | 0.1.0 | 确定性统一内核 | ✅ |
| F2 | 0.2.0 | 建模×游戏最小交叉切片 | ✅ |
| F3 | 0.3.0 | 时间轴与视频抽象求值 | ✅ |
| F4 | 0.4.0 | **只读渲染观察者 + 实时预览** | ⏳ 下一步 |
| F5 | 0.5.0 | 资产账本 + 可复现创作包（AssetRef / glTF / PNG / bundle） | 计划 |
| F6 | 0.6.0 | 最小 2D/3D 场景、几何与材质模型 | 计划 |
| F7 | 0.7.0 | Web 无限画布 + 蓝图双入口 MVP | 计划 |
| F8 | 0.8.0 | 图片引擎最小管线 | 计划 |
| F9 | 0.9.0 | 视频合成/输出最小管线 | 计划 |
| F10 | 0.10.0 | Desktop 外壳 + 可嵌入 SDK | 计划 |
| F11 | 0.11.0 | 插件契约与安全沙箱 | 计划 |
| F12 | 0.12.0 | 游戏 2D/3D 运行时补全（1.0 预验收） | 计划 |

> 1.0 明确不纳入：推流直播、多轨 NLE、B-rep/雕刻/UV、AAA 物理、多人协同、云渲染、移动端/插件市场（留给 1.x / 插件生态）。

---

## 文档导航

项目共 62 份文档（`docs/00`~`docs/61`），按阶段组织：

- **总览与需求**：[交付总报告](docs/00-交付总报告.md) · [PRD](docs/03-PRD.md) · [MVP 范围](docs/04-MVP范围.md) · [验收标准](docs/06-验收标准.md) · [能力评估与测试任务结论](docs/50-能力评估与测试任务结论.md)
- **产品设计（画布/蓝图设计储备）**：[信息架构](docs/07-信息架构.md) · [用户流程](docs/08-用户流程.md) · [线框与交互](docs/09-线框与交互说明.md) · [UI 风格与设计令牌](docs/10-UI风格与设计令牌.md) · [组件清单](docs/11-组件清单.md) · [微文案](docs/12-微文案.md)
- **架构与数据**：[技术栈选型](docs/14-技术栈选型.md) · [整体架构](docs/15-整体架构方案.md) · [状态实体建模](docs/21-内核状态实体建模.md) · [接口契约](docs/26-接口契约.md) · [接口 Mock 与黄金值](docs/28-接口Mock与黄金值.md)
- **P1 内核 / P2 建模游戏 / P3 视频**：[P2 需求与验收](docs/40-P2需求与验收.md) · [P3 需求与验收](docs/51-P3需求与验收.md) · [P3 黄金值与验收](docs/56-P3黄金值与验收.md) · [v0.3.0 发布说明](docs/59-P3发布说明-v0.3.0.md)
- **质量与安全**：[v0.1 质量门禁](docs/33-质量门禁结论.md) · [v0.2 质量门禁](docs/47-P2质量门禁结论.md) · [v0.3 质量门禁](docs/57-P3质量门禁结论.md) · [v0.3 安全复验](docs/58-P3安全复验.md)
- **发布运维**：[内核启动与验证](docs/30-内核启动与验证.md) · [回滚预案](docs/38-回滚预案.md) · [监控与运维手册](docs/39-监控与运维手册.md)
- **开发计划**：[未来开发计划补充建议](docs/60-未来开发计划补充建议.md) · [项目开发计划 v1.0](docs/61-项目开发计划-v1.0.md)

---

## 项目结构

```text
VibeLoom-Engine/
├── engine/
│   ├── vibeloom-world/      # 状态主权：图 / 哈希 / 快照 / 事件日志 / RNG
│   ├── vibeloom-eval/       # 统一求值器：EDIT / SIM / RENDER(预留)
│   ├── vibeloom-geom/       # 整数 AABB 几何谓词
│   ├── vibeloom-game/       # 角色步进 / 规则 / 可达性 / 跨域检查
│   ├── vibeloom-video/      # 时间轴 / 视野锥 / 帧求值与哈希
│   ├── vibeloom-contract/   # Agent 契约面 + 预算 + 帧/导出 API
│   └── vibeloom-abi/        # 窄 C ABI 骨架（预留）
├── cli/vloom/               # vloom 命令行（22 条命令）
├── docs/                    # 62 份文档（00~61）
├── scripts/                 # release_smoke.sh / backup_world.sh / golden 生成与静态门禁
├── tests/qa/                # QA 独立回归脚本
├── web/ · desktop/          # 后续外壳占位（设计见 docs/07~13）
├── .github/workflows/       # CI 配置（仓库 Actions 当前未启用）
├── Cargo.toml / Cargo.lock
└── LICENSE                  # Apache-2.0
```

---

## 开发与验证

```bash
cd VibeLoom-Engine

# 构建（零警告）与全量测试
cargo build --release --locked
cargo test --workspace --locked          # 140 passed / 0 failed

# 发布冒烟 / 确定性门禁
bash scripts/release_smoke.sh ./target/release/vloom

# QA 回归脚本（独立脚本）
bash tests/qa/01_core_determinism.sh
bash tests/qa/04_p2_crossdomain.sh
bash tests/qa/05_p3_timeline_video.sh
```

**提交前检查**：确定性逻辑无壁钟 / 浮点 / 无序集合；新能力只追加枚举判别式并升 `schema_version`；旧黄金值回归必须保持；任何新能力都必须能通过契约面（命令/查询/验证/快照）驱动。

---

## 参与贡献

- 先开 Issue 说明动机与范围；涉及核心语义/协议的改动请先讨论再编码。
- 遵循 `docs/` 中的契约与确定性规范（`schema_version`、枚举只追加、投影白名单、预算/只读约束）。
- PR 必须附：测试 / 黄金值更新说明、旧值回归、对应文档更新；如涉及新能力，请同步更新 `docs/61` 计划状态。

---

## 许可证

本项目以 **Apache License 2.0** 发布，详见 [LICENSE](LICENSE)。
