# VibeLoom / 织界 · P2 架构与 crate 划分（建模 + 游戏最小交叉切片）

> 文档编号：41 ｜ 版本：v0.2.0-P2 ｜ 阶段：Phase 2 架构设计 ｜ 产出角色：架构师 高见远
> 依据 Skill：`architecture.architecture_blueprint` / `architecture.repo_structure_standard` / `architecture.environment_strategy`
> 执行模式：**严格模式（strict）**
> 上游输入：docs/40（P2 需求与验收，唯一需求裁决）+ docs/14/15/22/23/26/28/30（v0.1 已锁定决策）
> 下游：docs/42（数据结构/枚举）、docs/43（接口契约/CLI）、docs/44（测试/风险）；后端按 41~44 施工
> 范围：本轮**只做架构与契约**，不写实现代码；不改 `engine/`、`cli/` 源码，不改 `Cargo.toml`（后端落地时按本文清单改）

---

## 一、结论

- **当前判断**：P2 不新建 World / 不新增命令判别式 / 不新增事件判别式；只在同一张可执行创作图上追加 4 个内建节点类型（disc 5~8），用两个**纯函数领域 crate**（`vibeloom-geom`、`vibeloom-game`）承载几何与规则语义，状态主权仍唯一归 `vibeloom-world`（`Node.params`）。
- **推荐动作**：① 领域 crate 只提供 `&World -> 纯数据` 的纯函数（不持状态、不写 World）；② SIM 每 tick 的"应用 pending → 规则步进 → tick++ → 增量求值 → 哈希"收束到 **唯一入口 `vibeloom_eval::tick_once`**，以 staging 克隆保证 tick 原子性；③ 逻辑哈希投影 / `DOMAIN_SEP` / `SnapshotPayload` / `CommandPayload` / `Event` **零结构改动**，P2 节点靠既有 `kind + params + inputs` 自然进哈希。
- **是否阻塞下一步**：否。依赖方向、求值路径、tick 顺序、原子性口径一次性写死，后端可照图施工。
- **最大风险**：① 浮点渗入几何判据导致哈希分叉（R-P2-01）；② tick 内"规则步进"与"pending 应用"顺序或原子性实现漂移（R-P2-06/R-P2-07）；③ 改动哈希口径导致 GH-01~06 回退（R-P2-04）；④ 引入领域 crate 后出现反向依赖或领域私存状态（破坏 IV / docs/15 分层纪律）。

---

## 二、新增 crate 与依赖关系

### 2.1 依赖图（最终形态）

```text
                       ┌──────────────┐
                       │  vloom (bin) │  CLI 外壳（零新增子命令）
                       └──────┬───────┘
                              │
                       ┌──────▼───────────┐
                       │ vibeloom-contract│  L2 契约面（命令/查询/语义查询/验证/快照回放）
                       └─┬───┬───┬────┬───┘
             ┌───────────┘   │   │    └──────────────┐
             ▼               ▼   ▼                   ▼
   ┌──────────────┐  ┌──────────────┐        ┌──────────────┐
   │ vibeloom-eval│  │vibeloom-world│        │vibeloom-abi  │
   │ 统一求值器    │─►│ ★状态主权★   │        │ ABI 预留      │
   └───┬──────┬───┘  └──────▲───────┘        └──────────────┘
       │      │             │
       │      ▼             │
       │  ┌──────────────┐  │
       └─►│vibeloom-game │──┘   （game → world 只读类型；game → geom）
          └──────┬───────┘
                 ▼
          ┌──────────────┐
          │vibeloom-geom │  叶子 crate：零内部依赖（仅 std）
          └──────────────┘
```

### 2.2 依赖白名单（唯一权威，禁止表外依赖）

| crate | 允许依赖（内部） | 禁止 |
|---|---|---|
| `vibeloom-geom`（新） | 无（仅 `std`） | 禁依赖 world/eval/contract/game/serde/浮点数学库 |
| `vibeloom-game`（新） | `vibeloom-geom`、`vibeloom-world` | 禁依赖 eval/contract/cli；禁建全局/静态可变状态 |
| `vibeloom-world` | 不变（serde/postcard/sha2/thiserror/serde_json） | **禁依赖 geom/game/eval/contract**（防反向依赖） |
| `vibeloom-eval` | 既有 + 新增 `vibeloom-geom`、`vibeloom-game` | 禁依赖 contract/cli |
| `vibeloom-contract` | 既有 + 新增 `vibeloom-game`（直接调语义查询/规则；`vibeloom-geom` 经 eval/game 间接） | 禁依赖 cli |
| `vibeloom-abi` | 不变 | 不变 |
| `vloom` | 不变（经 contract 重导出拿新类型） | 禁直连 geom/game/world 实现业务规则 |

> `Cargo.toml` 变更（后端执行）：workspace `members` 追加 `engine/vibeloom-geom`、`engine/vibeloom-game`；`workspace.dependencies` 追加两条 path 依赖；`vibeloom-eval` / `vibeloom-contract` 的 `Cargo.toml` 按上表追加。**`build.rs` 不新增**。

### 2.3 领域 crate 三条铁律（架构级约束）

1. **零独立状态**：`vibeloom-geom` / `vibeloom-game` 内不得出现 `static`/`lazy_static`/`thread_local`/全局缓存/文件 IO；Actor 位置、Rule 参数、Goal 参数唯一驻留在 `World.nodes[*].params`。
2. **纯函数进出**：领域函数签名一律 `fn(..., &World) -> Result<纯数据, VlimoError>` 或 `fn(几何值) -> 几何值`；**不得接收 `&mut World`**（状态写入由 `vibeloom-eval`/`vibeloom-world` 的窄函数完成）。
3. **确定性**：禁 `SystemTime`/`Instant`/`rand`/`HashMap`/`HashSet`；遍历一律按 `NodeId` 升序（`BTreeMap` 天然序）；禁 `f32`/`f64`/`sqrt`/`powf`/`to_radians`（见 docs/44 静态门禁）。

---

## 三、新增/修改文件布局

```text
engine/
├── vibeloom-geom/                 # 【新增】叶子 crate：整数 AABB 谓词
│   ├── Cargo.toml                 # 无内部依赖
│   └── src/
│       ├── lib.rs                 # pub mod aabb; pub use aabb::*;
│       └── aabb.rs                # Aabb{i128×6}、构造/谓词/点落区/台阶带
├── vibeloom-game/                 # 【新增】整数移动规则 / rollout / 4 条不变量判据
│   ├── Cargo.toml                 # deps: vibeloom-geom, vibeloom-world
│   └── src/
│       ├── lib.rs                 # 模块聚合 + 重导出
│       ├── state.rs               # ActorState / ActorMove / Z_FLOOR；collect_boxes / binding 校验
│       ├── rules.rs               # step_actor_once（纯核心）/ plan_tick（纯，按 NodeId 升序）
│       ├── eval.rs                # 4 个新节点的输出值函数 + goal_contains_point
│       ├── reach.rs               # ReachReport + reach()（纯 rollout，复用 rules::step_actor_once）
│       └── checks.rs              # SQ-01~04 判据 → CheckOutcome{passed, detail}
├── vibeloom-world/                # 【修改】仅类型/校验，不加领域逻辑
│   └── src/{types.rs,error.rs,txn.rs,snapshot.rs,world.rs}
├── vibeloom-eval/                 # 【修改】节点求值 dispatch + tick_once 唯一 tick 实现
│   └── src/{evaluator.rs,edit.rs,sim.rs,lib.rs}
├── vibeloom-contract/             # 【修改】semantic.rs 新 trait + validation 扩展 + step 重写
│   └── src/{semantic.rs(新),validation.rs,command.rs,query.rs,lib.rs}
cli/vloom/src/
├── main.rs                        # 【修改】init 增加 --schema-version
└── commands/{init.rs,node.rs,graph.rs,verify.rs}   # 【修改】按 docs/43 命令面
```

---

## 四、节点求值集成路径

### 4.1 `compute_node` 的 dispatch（`vibeloom-eval::evaluator`）

| disc | 节点 | 求值入口（eval 调 game/geom，纯读 `params`/`&World`） | 输出（`LeI128`） | 溢出 |
|---|---|---|---|---|
| 0..4 | v0.1 五节点 | **行为完全不变** | 同 v0.1 | 同 v0.1（`EVAL_ERROR`） |
| 5 | `Box` | `game::eval::box_output(&params)` → `z + sz`（i128 计算、须回窄 i64） | 顶面高度 | `EVAL_ERROR` |
| 6 | `Actor` | `game::eval::actor_output(&params)` → `z` | 底面高度 | 无（i64 恒可表示） |
| 7 | `MoveRule` | `game::eval::move_output()` → `0`（保留常量，防状态泄露进值） | `0` | 无 |
| 8 | `Goal` | `game::eval::goal_output(world, &goal_id)` → 存在 Actor 底面中心落区则 `1` 否则 `0` | `1/0` | 无（几何用 i128） |

- 输出只进 `value_cache`（**不进哈希**、不进快照逻辑字段），与 v0.1 一致。
- `Goal` 的取值依赖**各 Actor 的 `params`（x,y,z）**而非其 `value_cache`，故不依赖拓扑序；但为确定性仍按 `topo_order` 计算。
- `compute_node` 遇到未知 disc（postcard 反序列化已挡）或参数缺失 → `ERR_PARAM_TYPE`（参数缺失属损坏状态）。

### 4.2 EDIT 增量重算的 dirty 覆盖规则

既有机制（`eval_incremental`：seeds → 下游闭包 → `topo_order` 重算）**不改**。P2 追加一条观察者规则：

> **P2 观察者规则**：若世界中存在任一 P2 节点（disc 5~8），则每次 `eval_incremental` 的 dirty 集合**恒并入全部 `Actor` 节点与全部 `Goal` 节点**（按 `NodeId` 升序，去重）。

- 理由：① `Goal` 无输入端口（docs/40 §2），其输出随 Actor 位置变化，无法经边传播；② Actor 输出只读自身 params，恒重算代价 O(1)；③ Goal 数量受控（#Goal × O(#Actor) 判点）。
- 回归保证：v0.1 纯参数化世界（无 disc 5~8）**不触发**该规则，dirty/`affected_nodes` 与 v0.1 完全一致（GH-03~06、A-EVAL 不变）。
- `MoveRule`（依赖 Actor）经既有 `link` 边（`actor` 端口）进入下游闭包；其输出为常量 `0`，重算无副作用。
- 缓存指纹：P2 节点指纹在 v0.1 口径（kind + params + inputs 及上游指纹）之上，`Goal` 额外并入**全部 Actor 的 `(NodeId, params)`**；`cache_fingerprint` 不进哈希/快照（仅用于复用判定）。

### 4.3 SIM tick 唯一实现：`vibeloom_eval::tick_once`

> 现状问题：v0.1 存在两份 tick 顺序实现（`vibeloom-eval::sim::step_sim` 与 `vibeloom-contract::command::Contract::step`），P2 必须收敛为**一份**，否则规则步进位置必漂移（R-P2-06）。

```rust
// vibeloom-eval（唯一 tick 实现，两处调用方共用）
pub struct TickFrame {
    pub before: LogicalHash,
    pub after: LogicalHash,
    pub applied: Vec<(CmdId, Vec<NodeId>)>, // 本 tick 应用的 pending（CmdId 升序）
}

/// 单 tick 原子推进（**全部在 staging 克隆上**，任一步 Err → 原 World 零变更）
pub fn tick_once(world: &mut World) -> Result<TickFrame, VlimoError> {
    let before = world.hash();
    let mut staging = world.clone();                       // ① 原子边界
    let applied = txn::apply_pending(&mut staging)?;       // ② PENDING 全部应用（失败整体无效）
    let moves = vibeloom_game::rules::plan_tick(&staging)?; // ③ 规则步进（纯计算，Err=EVAL_ERROR）
    vibeloom_world::apply_actor_moves(&mut staging, &moves)?;// ④ 写入 Actor.params（窄 i64，Err=EVAL_ERROR）
    staging.tick = LeU64::new(staging.tick.value().checked_add(1).ok_or(VlimoError::EvalError)?); // ⑤
    let seeds: BTreeSet<NodeId> = applied.iter().flat_map(|(_, a)| a.iter().cloned())
        .chain(moves.iter().map(|m| m.node_id.clone())).collect();                              // ⑥
    eval_incremental(&mut staging, if seeds.is_empty() { None } else { Some(&seeds.iter().cloned().collect::<Vec<_>>()) })?;
    staging.recompute_hash();                                                                    // ⑦
    let after = staging.hash();
    *world = staging;                                                                            // ⑧ 提交
    Ok(TickFrame { before, after, applied })
}
```

**tick 内固定顺序（写死，不得调换）** = docs/40 §2.2：

| 序 | 动作 | 说明 |
|---|---|---|
| 1 | 应用本 tick 全部 `PENDING` 命令（原子） | `txn::apply_pending`；清空 pending、`rebuild_derived` |
| 2 | 规则步进：有效 `MoveRule` 按 `NodeId` 升序，对**唯一 Actor** 逐条施压一次 | `game::rules::plan_tick` + `apply_actor_moves`；绑定无效/非唯一 Actor → 本 tick 不移动（不报错） |
| 3 | `tick += 1` | 保 GH-04 口径（哈希含 tick） |
| 4 | 增量求值（缓存） | seeds = pending affected ∪ 被改写 Actor；P2 世界恒并入 Actor/Goal（§4.2）；**不进哈希** |
| 5 | 计算 `logical_hash` | 唯一入口 `compute_logical_hash`，口径不变 |
| 6 | 提交 `*world = staging` | 之后由 contract 记事件/落盘 |

**事件顺序（与 v0.1 完全一致，由 `Contract::step` 在 `tick_once` 成功后执行）**：若 `applied` 非空先记 `TXN_APPLIED`（`cmd_ids`、`affected_nodes`、`before/after`），随后**每 tick 必记 `TICK_HASH`**（`before/after`）；`per_tick_hash.push(after)`。

**原子性 / 失败语义（严格）**：
- 任一步 `Err`（`apply_pending` / `plan_tick` / `apply_actor_moves` / `eval_incremental`）→ **整个 tick 零变更**：`world` 字节与 `hash` 不变、pending 队列原样保留（下次 tick 可重试）、**不写 `TXN_APPLIED`/`TICK_HASH` 事件**、返回该错误码（溢出 = `EVAL_ERROR`，退出码 1）。
- `step --ticks N` 逐 tick 各自原子：第 k tick 失败 → 1..k-1 已提交保留，第 k tick 零变更，命令返回 `EVAL_ERROR`。
- `Contract::step` 的 `per_tick_hash` 只收集成功 tick；`final_hash` = 失败前的 `world.hash()`（错误响应 `data:null`，以 code 为准）。

### 4.4 rollout（`reach` / SQ-01）与 SIM 同源

- `game::rules::step_actor_once(boxes, actor_state, rule_params) -> Result<MoveOutcome, VlimoError>` 是**唯一**移动规则实现；`plan_tick`（SIM）与 `reach`（rollout）都只调用它（禁止各写一套 → 保证"查询=不变量=模拟"三者一致，docs/40 §3.1）。
- rollout 是**纯函数**：入参 `&World`，内部只构建局部只读视图（Actor 状态 + Box 列表 + 有效 MoveRule 列表），**不应用 pending、不推进 tick、不写事件、不落盘、不耗预算**；最多 `horizon`（1..60）步；第 0 步先判 Goal 含当前 Actor 底部中心。
- 唯一性口径与 SIM 一致：**仅当世界 Actor 数 == 1** 时规则步进生效（0 个或 ≥2 个 Actor → rollout 不移动，语义 = SIM 也不会移动）；SQ-01 在 rollout 前先以 `no_actor` / `actor_count=N` 拒绝。

---

## 五、演化状态口径（Actor 位置）

| 项 | 结论 |
|---|---|
| 权威位置 | `Node.params["x"/"y"/"z"]`（`LeI64`），**唯一可变处 = SIM tick 的规则步进**（经 `apply_actor_moves`） |
| 进哈希 | 是。`NodeProjection{kind, params, inputs}` 已包含 → 随 `params` 进 `postcard(projection)` |
| 进快照 | 是。`SnapshotPayload.graph.nodes[*].params`（既有结构，零新增字段）→ `restore` 后位置逐字节复原 |
| 进事件 | 间接：`TXN_APPLIED`/`TICK_HASH` 的 `hash_before/hash_after` 覆盖 |
| 不进哈希 | `value_cache`、`cache_fingerprint`、`support_box`/`grounded`（实时派生，由 `actor_state` 计算）、任何派生索引 |
| 写入口 | 仅 `apply_actor_moves`（供 `tick_once` 调用）；**不新增 CLI 命令**、不新增 `CommandPayload` 变体（IV-P2-04：只通过 `node add/set-param/link` 配置，位置只由规则演化） |
| 初始位置 | `node add --type actor --params x=.. y=.. z=..` 写入 params（常规 add，下一 tick 生效） |

---

## 六、数值与常量口径

| 口径 | 规则 |
|---|---|
| 参数类型 | 一律 `LeI64`（i64）；节点参数无浮点、无字符串 |
| 中间运算 | 一律 `i128` + `checked_*`；溢出 → `EVAL_ERROR`，禁止 wrap/saturating 静默截断 |
| 几何坐标 | `vibeloom-geom::Aabb` 三轴 min/max 用 **`i128`**（由 i64 参数加宽构造，`x+sx`/`x±radius` 等永不溢出 → 谓词本身无失败分支） |
| 回写约束 | 一切要写回 `Actor.params` 的值（新 x/y/z）必须 `i64::try_from(i128)` 成功，否则 `EVAL_ERROR`（整 tick 回滚） |
| 常量 | `Z_FLOOR: i64 = -1_000_000_000`（`game::state`）；`HORIZON_MIN=1`、`HORIZON_MAX=60`（`game::state`）；`MAX_TICKS=5000`、`TICK_COST=2`、`BUDGET_MAX_COMMANDS=256`、`BUDGET_MAX_COST=10000` 不变 |
| 判据 | 全整数比较：内部相交 = 三轴 `max(min) < min(max)`（开区间）；footprint 相交 = x,y 两轴同式；点落区 = 左闭右开；上台阶 = `z < top ≤ z+step_max`（闭区间；用 i128 比较） |
| 禁浮点 | `vibeloom-geom`/`vibeloom-game` 全 crate 禁 `f32/f64/sqrt/powf/to_radians`（docs/44 静态 grep 门禁） |

---

## 七、与 v0.1 的兼容边界（不可动清单）

| 对象 | P2 处理 | 结论 |
|---|---|---|
| `DOMAIN_SEP` = `b"VIBELOOM_LOGIC_V1"` | 不改 | 版本在哈希前缀 `schema_version:LeU32`，空世界 sv=2 = GH-02（已存在） |
| `LogicalStateProjection` 6 字段 / `NodeProjection` 3 字段 | 不改 | 新节点复用 `kind(5..8)+params+inputs` → 编码自然覆盖 |
| `postcard` + 定长 LE wrapper 混合编码口径 | 不改 | 参数值 `LeI64` 定长 8B；容器长度仍 varint |
| `SnapshotPayload` 10 字段 / VLSNAP1 格式 | 不改 | `schema_version` 已在 payload 内 |
| `CommandPayload` 6 变体 / `CommandKind` 6 变体 | 不改 | `NodeAdd{kind,params}` / `SetParam{key,value}` / `Link` 已够用 |
| `EventType` 6 变体 / `Event` 11 字段 / chain_hash 预映像 | 不改 | IV-P2-06：无新增事件判别式 |
| 预算 256 命令 / 10000 成本 / `MAX_TICKS=5000` | 不改 | P2 节点不新增命令类型，成本沿用 `NodeAdd=10/SetParam=1/Link=2/Step=ticks×2` |
| 只读命令面（query/validate/hash/events/audit/list/graph） | 不改语义，只扩展 | 新增 `SemanticApi` 同为 `&self`，`check_no_mut_world.sh` 必须零命中 |
| v0.1 黄金值 GH-01~06、GH-E1/E2 | **必须保持** | 同状态同编码 ⇒ 同哈希；GH-01 由 `init --schema-version 1` 覆盖（docs/40 §6 已登记） |
| 默认 `init` 的 `schema_version` | 1 → **2** | 空世界默认哈希 GH-01 → GH-02（已登记口径变更，见 docs/44 §七） |

---

## 八、待确认项（提请主理人）

| 编号 | 项 | 本文取定 | 影响 |
|---|---|---|---|
| A-41-01 | `validate` FAIL 的 CLI 退出码与 `ok` | 退出码 4、`ok=false`、`data.results` 保留（原实现 exit 0/ok=true） | 对齐 docs/26 §3.4 与 docs/40 ⑬；v0.1 QA 脚本需复核 |
| A-41-02 | `validate` 是否写 `VALIDATE` 事件 | **不写**（保持纯函数零副作用、事件条数不变，满足 FV-P2-05） | 与 docs/40 IV-P2-06 的措辞略有张力，取"条数不变"为主断言 |
| A-41-03 | 多 Actor 世界规则步进 | 仅 Actor==1 时执行；否则不移动（SIM/rollout 一致），由 SQ-01 `actor_count=N` 暴露 | 避免未定义行为；X-07 已声明多 Actor 不属本轮 |
| A-41-04 | rollout 是否应用 pending | **不应用**（pending 属未生效变更） | 纯函数、可重入、与"当前状态"语义一致 |
