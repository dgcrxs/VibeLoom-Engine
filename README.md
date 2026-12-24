<div align="center">

**简体中文** ｜ [English](README.en.md)

# VibeLoom · 织界

**为 Vibecoding 原生设计的确定性创作底座 · 为 2D / 3D 创作而生**

*VibeLoom — a deterministic creative world loom for vibecoding*

[![License](https://img.shields.io/badge/License-Apache%202.0-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-1.75%2B%20%7C%20edition%202021-orange.svg)](https://www.rust-lang.org/)
[![Version](https://img.shields.io/badge/version-v0.6.0-22D3EE.svg)](https://github.com/dgcrxs/VibeLoom-Engine/releases/tag/v0.6.0)
[![Docs](https://img.shields.io/badge/docs-90%20%E4%BB%BD-818CF8.svg)](docs/00-交付总报告.md)
[![Tests](https://img.shields.io/badge/tests-179%20passed-brightgreen.svg)](#开发与验证)
[![Status](https://img.shields.io/badge/status-F6%20scene%20geometry-22D3EE.svg)](#当前状态)

</div>

---

**VibeLoom（织界）** 是一个为 Vibecoding 原生设计的确定性创作底座，面向 2D / 3D 创作。它把建模、游戏、视频与 AI Agent 的操作**编织到同一张可执行创作图**上：共享同一套事务、快照、查询、验证与回放。

> **当前版本 v0.6.0**：在确定性无头内核之上，新增**最小 2D/3D 场景、几何与材质模型**——schema v5、6 类整数/定点描述符节点（`Shape2D`/`Mesh`/`Transform`/`Material`/`UV`/`Extrude`）、纯函数 `Box→Mesh` 与 `Extrude` 派生、独立只读场景图投影 `SceneGraphDescription` 与独立哈希域 `VIBELOOM_SCENE_GRAPH_V1`、`SceneApi` 与 `vloom scene describe|mesh`，并让 Web 只读预览壳加载 F6 场景图描述、以 SVG DOM BigInt 线框渲染。
> 逻辑层全程整数/定点、禁浮点（浮点换算仅在渲染层）；场景图是**确定性整数描述符与线框预览**，无像素光栅、无真实 GPU 3D、无 B-rep/NURBS/布尔/雕刻/UV 展开、无完整 glTF 材质库、无 Web 可写画布。本项目是**可验证的创作内核与预览底座**，不是完整的游戏 / 建模 / 视频 / 图片引擎。

---

## 目录

- [亮点](#亮点)
- [当前状态](#当前状态)
- [架构总览](#架构总览)
- [快速开始](#快速开始)
- [体验确定性](#体验确定性)
- [CLI 速查](#cli-速查)
- [资产账本与可复现创作包](#资产账本与可复现创作包)
- [只读预览壳](#只读预览壳)
- [场景图与材质模型](#场景图与材质模型)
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
- **一张领域无关的可执行图**：节点带类型、参数、显式输入依赖与输出；当前共 **19 类节点**（算术 5 + 建模/游戏 4 + 视频 3 + 资产 1 + 场景/几何/材质 6），共享事务、快照、查询、验证与跨域不变量。
- **Agent 原生契约面**：命令面（纯数据命令 + schema + 预算限流）/ 查询面（只读，零可变引用）/ 验证面（纯函数不变量）/ 快照回放面 / 只读观察者面 / 资产与创作包 API；`{ok, code, data, error}` 统一返回体、**32 条 `vloom` 叶子命令（21 个顶层命令组）**。
- **只读渲染观察者**：`vibeloom-observe` 从 World 快照纯函数投影出确定性场景描述 JSON（含 `source_hash` / `schema_version` / 渲染项 / 相机与关键帧 / `frame_summary`）；观察者全 `&self`、零写状态，渲染前后 `world.bin` 字节一致。
- **最小 2D/3D 场景图与材质描述符**：`vibeloom-scene` 以纯只读整数/定点投影生成 `SceneGraphDescription`（14 顶层键，独立域 `VIBELOOM_SCENE_GRAPH_V1` 23B），纯函数 `Box→Mesh`（8 顶点 / 12 面）与 `Extrude` 派生，`Material` 的 PBR 参数与 PNG 纹理 `AssetRef` 接入 F5 资产库；布局与 `render_hints` 不进任何哈希，浮点换算仅在渲染层。
- **内容寻址资产账本与可复现包**：`vibeloom-asset` 以 SHA-256 寻址资产 blob（`<world>/.vibeloom/assets/<64hex>`），确定性 manifest 与单文件 bundle 各自独立哈希域；`bundle verify` / `bundle replay` 完全只读、忽略 `--world`、零写盘，可隔离重建并比对逻辑哈希。
- **可逆、可审计**：`VLSNAP1` 快照 + 原子 restore + 同哈希回放；只追加事件日志 + `chain_hash` 防篡改 + `audit` 因果审计。
- **版本化演进**：`schema_version` 支持 1 / 2 / 3 / 4 / 5（`init` 默认 5）；枚举判别式只追加；旧黄金值可用 `--schema-version 1|2|3|4` 复现，v1~4 世界字节与逻辑哈希零漂移。
- **确定性门禁**：**179 项测试、6 个 `verify` 场景**，可在本地 / CI 直接跑；质量门禁与安全复验已放行（v0.1 ~ v0.6）。

---

## 当前状态

**v0.6.0 — F6 最小 2D/3D 场景、几何与材质模型**

| 版本 | 交付 | 说明 |
|---|---|---|
| **v0.1.0** | 确定性统一内核 | World / 事务 / EDIT 增量 + SIM tick / 逻辑哈希 / 快照回放 / 事件链与审计 / 四面契约 / 预算 / `vloom` |
| **v0.2.0** | 建模 × 游戏最小交叉切片 | `box` / `actor` / `move` / `goal`；整数 AABB、运动/落地/阻挡、可达性与跨域不变量；`verify p2-cross-domain` |
| **v0.3.0** | 时间轴与视频抽象求值 | `camera` / `keyframe` / `compositor`；纯函数帧采样、`frame_hash` / `seq_hash`、JSON 序列导出、相机/关键帧不变量；`verify p3-timeline-video` |
| **v0.4.0** | 只读渲染观察者与实时预览 | `vibeloom-observe` + `ObserveApi::project_scene`、`vloom preview`、场景描述 JSON + 确定性 SVG 线框静态回退、`web/` 只读预览壳（WebGPU→WebGL2→SVG DOM 三级降级）、`verify f4-readonly-preview` |
| **v0.5.0** | 资产账本与可复现创作包 | schema v4 + `NodeType::Asset=12`、`vibeloom-asset`、内容寻址资产库与 `AssetApi`/`BundleApi`、`vloom asset`（import/list/export/manifest）+ `vloom bundle`（export/verify/replay）、glTF/OBJ/PNG 最小校验、确定性 manifest/bundle、`verify f5-asset-bundle`、Web 壳 schema v4 兼容 |
| **v0.6.0** | 最小 2D/3D 场景、几何与材质模型 | schema v5 + 6 描述符节点 `Shape2D`/`Mesh`/`Transform`/`Material`/`UV`/`Extrude`（disc 13..18）、`vibeloom-scene`、纯函数 `Box→Mesh` 与 `Extrude` 派生、`SceneApi`、`vloom scene describe|mesh`、独立 `SceneGraphDescription` 与 `VIBELOOM_SCENE_GRAPH_V1`(23B)、`verify f6-scene-geometry`、Web 只读壳 F6 场景图与 SVG DOM BigInt 线框 |

**已实现**：headless 内核、CLI 契约面、快照/回放/审计、6 个 verify 门禁、**11 个 Rust crate**、**Web 只读预览壳**、**90 份设计与验收文档**。

**尚未实现（请勿误判为已有能力）**：

- 无真实像素帧 / 光栅化 / 着色器 / 光照 / 粒子（F4 预览为确定性线框投影，F6 为确定性整数描述符场景图与 SVG DOM 线框；WebGPU/WebGL2 硬件档未在容器环境实测，回退档已实测）；
- 无 Web 无限画布 / 蓝图编辑 / 节点增删改 / 命令提交（`web/` 仅只读预览壳，写画布留 F7；`desktop/` 仍为空）；
- 资产能力仅限最小结构校验、元数据摘要与字节级还原：无 `.glb`、无图像/像素解码、无网格/B-rep/DCC 解码、无外部 URI 引用（保证自包含）；F6 的 `Mesh`/`Material` 仅是可读描述符与纯函数整数派生，无完整 glTF 材质库 / UV 展开 / 布尔 / 雕刻；
- 无动画 / 音频 / 物理引擎 / 图像与视频编解码（P3 的「帧」仍是**抽象描述**，仅可哈希、可导出 JSON）。

> 完整能力评估见 [`docs/50-能力评估与测试任务结论.md`](docs/50-能力评估与测试任务结论.md)；F5 范围边界见 [`docs/72-F5需求与验收.md`](docs/72-F5需求与验收.md) §1.2，F6 范围边界见 [`docs/81-F6需求与验收.md`](docs/81-F6需求与验收.md) §1.2。

---

## 架构总览

```text
┌──────────────────────────────────────────────────────────────────────────┐
│ L3 外壳层        Web 只读预览壳（web/，三级降级） · CLI (vloom) · 桌面（未实现）  │
│                  ↑ 只读场景描述 JSON（唯一同源契约，零写状态）                   │
├──────────────────────────────────────────────────────────────────────────┤
│ L2 Agent 契约面  命令 │ 查询 │ 验证 │ 快照回放 │ 观察者 │ 场景图 │ 资产与包 + 预算/审计 │
├──────────────────────────────────────────────────────────────────────────┤
│ L1 确定性内核    vibeloom-eval → vibeloom-world（状态主权）                  │
│                  vibeloom-geom · vibeloom-game · vibeloom-video · abi      │
│ 只读投影/资产层  vibeloom-observe（场景描述 / SVG） · vibeloom-scene（场景图/派生） │
│                  vibeloom-asset（账本/bundle）                                     │
└──────────────────────────────────────────────────────────────────────────┘
```

| Crate | 职责 |
|---|---|
| `vibeloom-world` | **状态主权**：World / 图 / 依赖 / RNG / tick / 待处理命令 / 事件日志 / canonical 编码 / 逻辑哈希 / 快照 |
| `vibeloom-eval` | 统一求值器：EDIT 增量重算、SIM 固定 tick、RENDER 预留；Asset 与 6 类 F6 描述符分支 |
| `vibeloom-geom` | 整数 AABB 几何谓词（开/闭区间、落区、上台阶） |
| `vibeloom-game` | 角色步进 / 规则 / 可达性 rollout / 跨域检查 |
| `vibeloom-video` | 时间轴插值、视野锥、纯函数帧求值、frame/seq 哈希 |
| `vibeloom-observe` | **只读观察者**：World → 场景描述 JSON、`scene_hash`、确定性 SVG 线框（零写状态、禁浮点） |
| `vibeloom-scene` | **只读场景图与几何派生**：6 类描述符解析、纯函数 `Box→Mesh` 与 `Extrude` 派生、`SceneGraphDescription` 与 `scene_graph_hash`、规模护栏（`float_view.rs` 隔离于哈希路径之外） |
| `vibeloom-asset` | **资产账本与创作包**：glTF/OBJ/PNG 最小校验、内容寻址 blob 库、确定性 manifest/bundle、base64 与哈希域（只读纯函数） |
| `vibeloom-contract` | 契约面 + 预算 + 帧/导出 API + `ObserveApi` / `SceneApi` / `AssetApi` / `BundleApi`（只读） |
| `vibeloom-abi` | 窄 C ABI 骨架（预留，C 不持有状态） |
| `vloom` | CLI 二进制：一条命令 = 一次契约调用（32 条叶命令 / 21 个顶层组） |

---

## 快速开始

**环境要求**：Rust 1.75+（edition 2021）；Linux / macOS；无 GUI 依赖。Web 只读壳需任意支持 GET/HEAD 的静态文件服务（可选 Node ≥ 18）。

```bash
git clone https://github.com/dgcrxs/VibeLoom-Engine.git
cd VibeLoom-Engine

# 构建（release）
cargo build --release --locked

# 全量测试（预期 179 passed / 0 failed）
cargo test --workspace --locked

# 版本
./target/release/vloom --version    # vloom 0.6.0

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

其他五个门禁场景（自包含临时目录，不污染当前 world）：

```bash
$VLOOM verify --scenario p2-cross-domain       # 平台→角色→可达性→回退改高度
$VLOOM verify --scenario p3-timeline-video     # 纯函数帧采样/导出 + 不变量 + 零污染
$VLOOM verify --scenario f4-readonly-preview   # 只读场景投影 + SVG 同源 + 零状态污染
$VLOOM verify --scenario f5-asset-bundle       # 三类资产导入→manifest→bundle→verify→replay
$VLOOM verify --scenario f6-scene-geometry     # 6 类节点→场景图投影→Box→Mesh/Extrude 派生→零写与负例
```

> `init` 默认 `schema_version = 5`；用 `--schema-version 1` / `2` / `3` / `4` 可分别复现 v0.1 / v0.2 / v0.3 / v0.5 黄金值，旧世界字节与哈希零漂移；`6` 报 `ERR_SCHEMA_INVALID`。

---

## CLI 速查

全局选项：`--world <DIR>`、`--json`（默认）/ `--pretty`、`--seed <U64>`、`--budget <N>`（≤ 256）。

| 分组 | 命令 |
|---|---|
| 初始化 / 图编辑 | `init` · `node add/list/remove/set-param` · `link` · `unlink` · `graph` |
| 求值 / 查询 / 验证 | `eval` · `step --ticks <N>`（1..5000，ticks×2 计成本） · `query` · `hash` · `validate` · `events` · `audit` |
| 快照 / 回放 / 门禁 | `snapshot save/list/restore` · `replay` · `verify` |
| 时间轴 / 导出 | `frame --compositor <id> --at <t>` · `export --compositor <id> --out <file>` |
| 只读预览（F4） | `preview [--compositor <id>] [--at <t_ms>] [--scene-out <file>] [--svg-out <file>]` |
| 资产账本（F5） | `asset import --file <path> [--kind gltf\|obj\|png]` · `asset list` · `asset export --id <id> --out <file>` · `asset manifest --out <file>` |
| 可复现创作包（F5） | `bundle export --out <file>` · `bundle verify --bundle <file>` · `bundle replay --bundle <file> [--expect <hash>]` |
| 场景图与网格（F6） | `scene describe [--out <file>]` · `scene mesh [--node <id>]` |

- 返回体：`{"ok": bool, "code": string, "data": object|null, "error": string|null}`
- 退出码：`0` 成功 / `1` 通用或求值错误 / `2` 用法与 schema / `3` 预算 / `4` 验证失败 / `5` restore 失败 / `6` 确定性门禁失败
- 节点类型（19）：`const` `add` `sub` `mul` `neg` ｜ `box` `actor` `move` `goal` ｜ `camera` `keyframe` `compositor` ｜ `asset` ｜ `shape2d` `mesh` `transform` `material` `uv` `extrude`

---

## 资产账本与可复现创作包

`vloom asset` 与 `vloom bundle` 提供端到端、可复现的最小资产路径：外部文件经格式最小校验后以 SHA-256 内容寻址写入 `<world>/.vibeloom/assets/<64hex>`，同时登记 `Asset` 描述符节点（7 个整数参数 `av,h0..h3,kind,len`，大字节流不进逻辑哈希）；manifest 与 bundle 为确定性 canonical JSON，各自独立哈希域。

```bash
export VLOOM=./target/release/vloom
export D=tests/data
export W="$(mktemp -d /tmp/vloom_f5-XXXX)"

# 1) 初始化 v4 世界（默认），导入三类最小资产并应用
$VLOOM --world "$W" init
for kind in gltf obj png; do
  $VLOOM --world "$W" asset import --file "$D/f5_sample.$kind"
done
$VLOOM --world "$W" step --ticks 1

# 2) 只读账本与字节级还原（同哈希二次导入自动去重）
$VLOOM --world "$W" asset list
$VLOOM --world "$W" asset export --id <asset_node_id> --out /tmp/out.gltf

# 3) 确定性 manifest 与单文件 bundle（base64 内嵌资产 blob + VLSNAP1 快照 + 事件数组）
$VLOOM --world "$W" asset manifest --out /tmp/f5.manifest.json
$VLOOM --world "$W" bundle export --out /tmp/f5.bundle.json

# 4) 只读校验与隔离回放（完全忽略 --world、零写盘）
$VLOOM bundle verify --bundle /tmp/f5.bundle.json
$VLOOM bundle replay --bundle /tmp/f5.bundle.json --expect <0x...64hex>
```

- **格式边界**：`.gltf`（UTF-8 JSON，asset.version 2.x，统计 scenes/nodes/meshes/accessors/buffers，拒绝非 `data:` 外部 URI；不支持 `.glb`）；`.obj`（ASCII，统计 v/vt/vn/f，不校验材质与拓扑）；`.png`（签名 + chunk CRC32 + IHDR 尺寸/颜色类型，不解压不解码像素，导出字节级还原）。
- **四关前置**：`bundle export` 前须通过「快照可加载 / 事件链完整 / `pending_commands` 为空 / 全部 blob 存在且一致」，任一失败不产文件、不改世界。
- **只读 & 确定性**：`asset list/export/manifest` 与 `bundle verify/replay` 零写 `world.bin` / `events.log`，不消费预算、不追加事件；同参两次导出逐字节一致。
- **路径守卫与原子写**：`--out` 拒绝落在 `<world>/.vibeloom/` 内；临时文件 + `fsync` + `rename`，失败无 `.tmp` 与孤儿 blob。
- 规格见 [`docs/73-F5架构与资产账本设计.md`](docs/73-F5架构与资产账本设计.md)、[`docs/74-F5数据结构与枚举.md`](docs/74-F5数据结构与枚举.md)、[`docs/75-F5接口契约与CLI.md`](docs/75-F5接口契约与CLI.md)、[`docs/80-F5发布说明-v0.5.0.md`](docs/80-F5发布说明-v0.5.0.md)。

---

## 只读预览壳

`vloom preview` 从 World 快照纯函数投影出**场景描述 JSON**（固定键序、整数标量、禁浮点、`source_hash` 绑定投影瞬间状态），并可选输出确定性 SVG 线框静态回退；Web 壳加载同一份场景描述，二者逐元素同源，并兼容 schema v5 世界（Asset 与 F6 描述符节点不投影为 F4 渲染项）。

```bash
# 1) 从示例世界导出场景描述 + SVG 线框（不改动 World）
$VLOOM preview --world "$WORLD" \
  --scene-out ./sample.scene.json --svg-out ./sample.svg

# 2) 启动 Web 只读预览壳（仅静态 GET/HEAD，无写接口）
cd web && python3 -m http.server 8080
# 浏览器打开 http://localhost:8080/ ，选择 sample.scene.json 或同源 URL 加载
```

- **零写状态**：观察者与预览壳不修改 `world.bin` / `events.log`，不提交命令；视图缩放/平移/选中高亮属外壳私有，不进逻辑哈希。
- **三级确定性降级**：WebGPU 优先探测 → WebGL2 回退 → SVG DOM 保底（与 CLI SVG 同源）；任何环境不白屏。
- **只读约束**：无画布编辑、无节点增删改、无撤销重做、无 AI 提案确认（留 F7）。
- **同源与安全**：仅同源只读 GET（`credentials: 'omit'`），无 `innerHTML` / `eval`，SVG 使用 `createElementNS` + 属性白名单。
- 规格见 [`docs/65-F4数据结构与场景描述.md`](docs/65-F4数据结构与场景描述.md)、[`docs/66-F4接口契约与CLI.md`](docs/66-F4接口契约与CLI.md)、[`docs/63-F4预览壳UI与交互规范.md`](docs/63-F4预览壳UI与交互规范.md)。

---

## 场景图与材质模型

`vloom scene` 从 World 快照纯函数投影出**确定性场景图描述**（14 顶层键、整数/定点、禁浮点、独立域 `VIBELOOM_SCENE_GRAPH_V1` 23B），并纯函数派生 `Box→Mesh` 与 `Extrude` 网格描述符；`SceneApi` 全 `&self`、零写状态。

```bash
# 1) 从 qa09 冻结几何样例复现（真实可复制命令，见 docs/89 §6.2）
$VLOOM scene describe --world "$WORLD" --out /tmp/f6.scene_graph.json
# → code=SCENE_OK, scene_graph_hash = GH-F6-02
$VLOOM scene mesh --world "$WORLD"                 # 全部可派生网格摘要
$VLOOM scene mesh --world "$WORLD" --node n3       # 仅指定节点

# 2) Web 只读壳加载 F6 场景图描述（http://localhost:8080/?scene=f6）
cd web && python3 -m http.server 8080
```

- **6 类描述符节点**（`min_schema_version=5`，全整数/定点）：`Shape2D`（rect/circle/polyline/line）、`Mesh`（`src=0` 引用 F5 glTF/OBJ 资产 / `src=1` 程序化 box）、`Transform`（平移 mm、旋转 millidegree、缩放 milli-scale）、`Material`（rgba 0..255、metallic/roughness 0..1000、可选 PNG 纹理 `AssetRef`）、`UV`（u/v scale/offset 定点，1000=1.0）、`Extrude`（`contour` 端口绑定 `Shape2D`，整数 mm 挤出）。
- **整数/浮点隔离**：逻辑状态、`SceneGraphDescription` 与派生全整数/定点；`units.fixed_scale=1000`，浮点换算只在渲染层 `float_view.rs`（不进任何哈希）；静态门禁禁止哈希路径引用浮点模块。
- **独立哈希域与 F4 零漂移**：`SceneGraphDescription` 与 F4 `scene_hash` / `VIBELOOM_SCENE_V1` / `GH-F4-00~02` 完全并存且零改动；七域互斥；Web 仅本地重算 `scene_graph_hash`、以 BigInt 精确解析 i64 `h0..h3`，SVG DOM 线框回退、无写控件、防 XSS。
- 规格见 [`docs/81-F6需求与验收.md`](docs/81-F6需求与验收.md)、[`docs/82-F6架构与场景几何设计.md`](docs/82-F6架构与场景几何设计.md)、[`docs/83-F6数据结构与枚举.md`](docs/83-F6数据结构与枚举.md)、[`docs/84-F6接口契约与CLI.md`](docs/84-F6接口契约与CLI.md)、[`docs/89-F6发布说明-v0.6.0.md`](docs/89-F6发布说明-v0.6.0.md)。

---

## 确定性口径与黄金值

```text
logical_hash   = SHA256(DOMAIN_SEP("VIBELOOM_LOGIC_V1", 17B) ‖ schema_version:LeU32 ‖ postcard(logical_state_projection))
scene_hash     = SHA256(DOMAIN_SEP("VIBELOOM_SCENE_V1", 17B) ‖ schema_version:LeU32 ‖ postcard(scene_projection))
manifest_hash  = SHA256(DOMAIN_SEP("VIBELOOM_ASSET_MANIFEST_V1", 26B) ‖ manifest_schema_version:LeU32 ‖ canonical_json(manifest 除 manifest_hash))
bundle_hash    = SHA256(DOMAIN_SEP("VIBELOOM_BUNDLE_V1", 18B) ‖ bundle_schema_version:LeU32 ‖ canonical_json(bundle 除 bundle_hash 与 render_settings))
scene_graph_hash = SHA256(DOMAIN_SEP("VIBELOOM_SCENE_GRAPH_V1", 23B) ‖ scene_graph_schema_version:LeU32 ‖ canonical_json(SceneGraphPreimage 12 字段))
```

- **进哈希（逻辑层）**：节点身份 / 类型 / 参数 / 显式依赖 / 边 / 求值模式 / `rng_state` / `tick` / 待处理命令；资产字节只存资产库，**绝不进**逻辑哈希 / 快照 / 事件日志；
- **不进哈希（布局层）**：节点坐标、视口 pan/zoom、分组、注释、选中态（外壳私有；Web 预览壳遵守）；
- **编码**：标量定长小端 + 容器长度 postcard varint；逻辑层禁浮点；`units.fixed_scale = 1000` 仅为渲染层换算常量；
- **独立域**：`frame_hash` 用 `VIBELOOM_FRAME_V1`(17B)、`seq_hash` 用 `VIBELOOM_SEQ_V1`(15B)、`scene_hash` 用 `VIBELOOM_SCENE_V1`(17B)、`manifest_hash` 用 `VIBELOOM_ASSET_MANIFEST_V1`(26B)、`bundle_hash` 用 `VIBELOOM_BUNDLE_V1`(18B)、`scene_graph_hash` 用 `VIBELOOM_SCENE_GRAPH_V1`(23B)，七域互不可互换、不可比较；
- **快照**：`VLSNAP1` + 原子 rename + checksum；restore 原子，失败原状态字节不变。

| 黄金值 | 场景 | 哈希 |
|---|---|---|
| GH-01 | 空 World（sv=1） | `0xefa0a4dcb4efa7160a16b95752972d41be77b0eae07deb0e8d5e7861d03393d1` |
| GH-02 | 空 World（sv=2） | `0x19e525c1f2bcf1df50ab4a4af40180b0609e97465215af2a38b46bda77a3b984` |
| GH-04 | 单 Const n1=5 + tick=1（sv=1） | `0xfc4f7d7b00553235f3a5fb2bddf69e9f045b26e6f2e3c43713f882028e921782` |
| GH-P3-00 | 空 World（sv=3） | `0x316c5569c013dfe16bddf5ce78017ce0e305cdf2874441ab639eb803371c7274` |
| GH-P3-04 | P3 采样序列哈希 | `0xc8c6d5fc55683d954508bc08a6322b2453f98580d5024b79549470f2a04fffee` |
| GH-F4-00 | 场景描述投影哈希（只读） | `0xd8e09ca93540b3ea043e05d0a1947fad4464770df44a750767fd012180258bb3` |
| GH-F4-01 | 场景帧采样哈希 | `0x67df99196c1c2a70bb527e54ac5a0a3787f4df6541fa4792df523406d8bd75ae` |
| GH-F4-02 | 静态 SVG 线框 SHA-256 | `0x6b7a72c8ddf324f9ddc982e16fe39b3bf9094ab63ca99ea5269fc017d7513771` |
| GH-F5-00 | 空 World（sv=4）逻辑哈希 | `0x84b0bc6394c6ca6669861541c8f219c4ecb831e93a2b2445230f2f3a4e04e6ad` |
| GH-F5-01 | 三资产样例世界逻辑哈希 | `0xbde8f18a0ea676cef9142b8fade5e7e4e0a1c722bc1f984aee42201c6111007a` |
| GH-F5-02 | 确定性 manifest_hash | `0xe84e4466ad4b2f274644aac9894b3cd99d89b35884ed4191535988182b9dc4fc` |
| GH-F5-03 | 确定性 bundle_hash | `0x524d186e5fa36469bebd1bb8e0b035c5f4b8747668cdac56146e74826046ea4e` |
| GH-F5-04 | bundle 隔离回放逻辑哈希 | `0xbde8f18a0ea676cef9142b8fade5e7e4e0a1c722bc1f984aee42201c6111007a` |
| GH-F6-00 | 空 World（sv=5）逻辑哈希 | `0x2f582faba6d6b6014526151f5f67e7abe970db055967ee9eb2f5e5a1221597ed` |
| GH-F6-01 | 几何样例世界逻辑哈希（sv=5） | `0xdc35057734396cb913ec39154d82b33686e192b91ae35f9ae721309174ce8b6c` |
| GH-F6-02 | 确定性 `scene_graph_hash` | `0xca1cefd7b822acdd176c14f39b199341112fbea1d73f9019b93ad44f956d354b` |
| GH-F6-03 | `Box→Mesh` 派生哈希 | `0x1957eb306c68f6e1d7fa83be53b1036880f8c2dddaf8f14c7368a97ced2e5cfb` |
| GH-F6-04 | `Extrude` 派生哈希 | `0x0334079b8d38d838de5861706f9ccc9c86653482615dc425cc36954ced704b4f` |
| GH-F6-05 | 场景图描述 JSON 字节 SHA-256 | `0xcf51ba5b0c5da87b183a6b0c68b51d891d35092ab9aa53465590092c284a9b96` |

> 完整 GH 表（GH-01~06、GH-E1/E2、GH-P2-01~04、GH-P3-00~04、GH-F4-00~02、GH-F5-00~04、GH-F6-00~05）见 [`docs/28-接口Mock与黄金值.md`](docs/28-接口Mock与黄金值.md)、[`docs/56-P3黄金值与验收.md`](docs/56-P3黄金值与验收.md)、`tests/golden/gh_f4.json`、`tests/golden/gh_f5.json` 与 `tests/golden/gh_f6.json`；独立参考实现 `scripts/gen_gh_f4.py` / `gen_gh_f5.py` / `gen_gh_f6.py --check` 做三端逐字符比对。

---

## 质量与安全

| 门禁 | 结论 | 证据 |
|---|---|---|
| 全量测试 | ✅ **179 passed / 0 failed** | `cargo test --workspace --locked` |
| 确定性验证 | ✅ 6 个 `verify` 场景通过 | `save-step-restore` · `p2-cross-domain` · `p3-timeline-video` · `f4-readonly-preview` · `f5-asset-bundle` · `f6-scene-geometry` |
| QA 独立回归 | ✅ **407 PASS / 0 FAIL** | `tests/qa/01~09`（含前端端到端）+ 前端 `node --test` 27/27 |
| 质量门禁 | 🟢 放行 | [`docs/33`](docs/33-质量门禁结论.md) · [`docs/47`](docs/47-P2质量门禁结论.md) · [`docs/57`](docs/57-P3质量门禁结论.md) · [`docs/68`](docs/68-F4质量门禁结论.md) · [`docs/77`](docs/77-F5质量门禁结论.md) · [`docs/86`](docs/86-F6质量门禁结论.md) |
| 安全复验 | 🟢 放行（0 阻塞；F6 负向注入 116/0） | [`docs/35`](docs/35-上线安全门禁.md) · [`docs/48`](docs/48-P2安全复验.md) · [`docs/58`](docs/58-P3安全复验.md) · [`docs/70`](docs/70-F4上线安全门禁.md) · [`docs/79`](docs/79-F5上线安全门禁.md) · [`docs/88`](docs/88-F6上线安全门禁.md) |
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
| F4 | 0.4.0 | 只读渲染观察者 + 实时预览 | ✅ |
| F5 | 0.5.0 | 资产账本 + 可复现创作包 | ✅ |
| F6 | 0.6.0 | 最小 2D/3D 场景、几何与材质模型 | ✅ |
| F7 | 0.7.0 | **Web 无限画布 + 蓝图双入口 MVP** | ⏳ 下一步 |
| F8 | 0.8.0 | 图片引擎最小管线 | 计划 |
| F9 | 0.9.0 | 视频合成/输出最小管线 | 计划 |
| F10 | 0.10.0 | Desktop 外壳 + 可嵌入 SDK | 计划 |
| F11 | 0.11.0 | 插件契约与安全沙箱 | 计划 |
| F12 | 0.12.0 | 游戏 2D/3D 运行时补全（1.0 预验收） | 计划 |

> 1.0 明确不纳入：推流直播、多轨 NLE、B-rep/雕刻/UV、AAA 物理、多人协同、云渲染、移动端/插件市场（留给 1.x / 插件生态）。

---

## 文档导航

项目共 **90 份文档**（`docs/00`~`docs/89`），按阶段组织：

- **总览与需求**：[交付总报告](docs/00-交付总报告.md) · [PRD](docs/03-PRD.md) · [MVP 范围](docs/04-MVP范围.md) · [验收标准](docs/06-验收标准.md) · [能力评估与测试任务结论](docs/50-能力评估与测试任务结论.md)
- **产品设计（画布/蓝图设计储备）**：[信息架构](docs/07-信息架构.md) · [用户流程](docs/08-用户流程.md) · [线框与交互](docs/09-线框与交互说明.md) · [UI 风格与设计令牌](docs/10-UI风格与设计令牌.md) · [组件清单](docs/11-组件清单.md) · [微文案](docs/12-微文案.md)
- **架构与数据**：[技术栈选型](docs/14-技术栈选型.md) · [整体架构](docs/15-整体架构方案.md) · [状态实体建模](docs/21-内核状态实体建模.md) · [接口契约](docs/26-接口契约.md) · [接口 Mock 与黄金值](docs/28-接口Mock与黄金值.md)
- **P1 内核 / P2 建模游戏 / P3 视频**：[P2 需求与验收](docs/40-P2需求与验收.md) · [P3 需求与验收](docs/51-P3需求与验收.md) · [P3 黄金值与验收](docs/56-P3黄金值与验收.md) · [v0.3.0 发布说明](docs/59-P3发布说明-v0.3.0.md)
- **F4 只读预览**：[需求与验收](docs/62-F4需求与验收.md) · [预览壳 UI 与交互规范](docs/63-F4预览壳UI与交互规范.md) · [架构与渲染适配](docs/64-F4架构与渲染适配.md) · [数据结构与场景描述](docs/65-F4数据结构与场景描述.md) · [接口契约与 CLI](docs/66-F4接口契约与CLI.md) · [测试与风险](docs/67-F4测试与风险.md) · [质量门禁结论](docs/68-F4质量门禁结论.md) · [安全复验](docs/69-F4安全复验.md) · [上线安全门禁](docs/70-F4上线安全门禁.md) · [v0.4.0 发布说明](docs/71-F4发布说明-v0.4.0.md)
- **F5 资产账本与可复现创作包**：[需求与验收](docs/72-F5需求与验收.md) · [架构与资产账本设计](docs/73-F5架构与资产账本设计.md) · [数据结构与枚举](docs/74-F5数据结构与枚举.md) · [接口契约与 CLI](docs/75-F5接口契约与CLI.md) · [测试与风险](docs/76-F5测试与风险.md) · [质量门禁结论](docs/77-F5质量门禁结论.md) · [安全复验](docs/78-F5安全复验.md) · [上线安全门禁](docs/79-F5上线安全门禁.md) · [v0.5.0 发布说明](docs/80-F5发布说明-v0.5.0.md)
- **质量与安全（历史基线）**：[v0.1 质量门禁](docs/33-质量门禁结论.md) · [v0.2 质量门禁](docs/47-P2质量门禁结论.md) · [v0.3 质量门禁](docs/57-P3质量门禁结论.md) · [v0.3 安全复验](docs/58-P3安全复验.md)
- **发布运维**：[内核启动与验证](docs/30-内核启动与验证.md) · [构建与分发](docs/37-构建与分发.md) · [回滚预案](docs/38-回滚预案.md) · [监控与运维手册](docs/39-监控与运维手册.md)
- **F6 场景图与材质模型**：[需求与验收](docs/81-F6需求与验收.md) · [架构与场景几何设计](docs/82-F6架构与场景几何设计.md) · [数据结构与枚举](docs/83-F6数据结构与枚举.md) · [接口契约与 CLI](docs/84-F6接口契约与CLI.md) · [测试与风险](docs/85-F6测试与风险.md) · [质量门禁结论](docs/86-F6质量门禁结论.md) · [安全复验](docs/87-F6安全复验.md) · [上线安全门禁](docs/88-F6上线安全门禁.md) · [v0.6.0 发布说明](docs/89-F6发布说明-v0.6.0.md)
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
│   ├── vibeloom-observe/    # 只读观察者：场景描述 / scene_hash / SVG 线框
│   ├── vibeloom-scene/      # 只读场景图与几何派生：6 描述符 / Box→Mesh / Extrude / scene_graph_hash
│   ├── vibeloom-asset/      # 资产账本与创作包：格式校验 / blob 库 / manifest / bundle
│   ├── vibeloom-contract/   # Agent 契约面 + 预算 + 帧/导出/观察/场景图/资产/包 API
│   └── vibeloom-abi/        # 窄 C ABI 骨架（预留）
├── cli/vloom/               # vloom 命令行（32 条叶命令 / 21 个顶层组）
├── web/                     # F4/F6 只读预览壳（原生 ES Modules，零构建链；world schema v1~5）
├── desktop/                 # 后续外壳占位（F10）
├── docs/                    # 90 份文档（00~89）
├── scripts/                 # release_smoke.sh / backup_world.sh / golden 生成与静态门禁
├── tests/qa/                # QA 独立回归脚本（01~09）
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
cargo test --workspace --locked          # 179 passed / 0 failed

# 发布冒烟 / 确定性门禁
bash scripts/release_smoke.sh ./target/release/vloom

# QA 回归脚本（独立脚本）
bash tests/qa/01_core_determinism.sh
bash tests/qa/04_p2_crossdomain.sh
bash tests/qa/05_p3_timeline_video.sh
bash tests/qa/06_f4_readonly_preview.sh
bash tests/qa/08_f5_asset_bundle.sh
bash tests/qa/09_f6_scene_geometry.sh

# 黄金值独立参考实现三端比对
python3 scripts/gen_gh_f5.py --check tests/data/f5_sample.manifest.json tests/data/f5_sample.bundle.json
python3 scripts/gen_gh_f6.py --check tests/data/f6_sample.scene_graph.json

# Web 只读壳自测（Node ≥ 18）
node --test web/tests/sampler.test.mjs web/tests/scene_graph.test.mjs
```

**提交前检查**：确定性逻辑无壁钟 / 浮点 / 无序集合；新能力只追加枚举判别式并升 `schema_version`；旧黄金值回归必须保持；任何新能力都必须能通过契约面（命令/查询/验证/快照/观察者/资产）驱动；预览与 UI 层零写状态。

---

## 参与贡献

- 先开 Issue 说明动机与范围；涉及核心语义/协议的改动请先讨论再编码。
- 遵循 `docs/` 中的契约与确定性规范（`schema_version`、枚举只追加、投影白名单、预算/只读约束）。
- PR 必须附：测试 / 黄金值更新说明、旧值回归、对应文档更新；如涉及新能力，请同步更新 `docs/61` 计划状态。

---

## 许可证

本项目以 **Apache License 2.0** 发布，详见 [LICENSE](LICENSE)。
