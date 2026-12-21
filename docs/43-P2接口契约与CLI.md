# VibeLoom / 织界 · P2 接口契约与 CLI

> 文档编号：43 ｜ 版本：v0.2.0-P2 ｜ 阶段：Phase 2 接口设计 ｜ 产出角色：架构师 高见远
> 依据 Skill：`api.api_design_orchestrator` / `api.endpoint_contract_design` / `api.openapi_spec_generator`（映射为 Rust trait + CLI 命令面契约）
> 执行模式：**严格模式（strict）**
> 上游：docs/40（需求与验收）、docs/41（架构）、docs/42（数据结构）、docs/26（v0.1 契约面）
> 口径：**零新增子命令**；只扩展 `init` / `node add` / `query` / `validate` / `verify` 的参数与取值；返回体 `{ok, code, data, error}` 与退出码表不变

---

## 一、结论

- **当前判断**：P2 契约面新增 1 个只读 trait（`SemanticApi`，2 个方法，全 `&self`），扩展 `ValidationApi` 的规则集（3 → 7，条件启用），新增 3 个 CLI 取值（`--type box|actor|move|goal`、`--kind actor_state|reach`、`--scenario p2-cross-domain`）与 1 个选项（`init --schema-version`）。
- **推荐动作**：`validate` 不改 trait 签名；`query --kind` 新取值走 `SemanticApi`；`verify p2-cross-domain` 为自包含场景（隔离临时工作区，不读写 `--world`）。
- **是否阻塞下一步**：否。契约签名、JSON 形状、错误码、规则 detail 词表、场景断言全部给死。
- **最大风险**：`validate` FAIL 退出码由 0 改为 4（`ok=false`、`data.results` 保留），属对齐 docs/26 §3.4 与 docs/40 ⑬ 的已登记行为变更（A-41-01）；旧脚本若对 FAIL 断言 exit 0 需同步。

---

## 二、契约面 Trait 与结构（Rust 签名）

### 2.1 新增 `SemanticApi`（`engine/vibeloom-contract/src/semantic.rs`，全 `&self`）

```rust
pub trait SemanticApi {
    /// SQ-Q1：只读语义查询——Actor 当前几何/支撑状态
    fn actor_state(&self, actor: &NodeId) -> Result<ActorState, VlimoError>;
    /// SQ-Q2：只读语义查询——从当前状态做纯函数 rollout 的可达性报告
    fn reach(&self, actor: &NodeId, goal: &NodeId) -> Result<ReachReport, VlimoError>;
}

pub use vibeloom_game::{ActorState, ReachReport};  // DTO 归属 game crate，契约面重导出

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActorState {
    pub x: i64, pub y: i64, pub z: i64,
    pub radius: i64, pub height: i64,
    pub grounded: bool,
    pub support_box: Option<NodeId>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReachReport {
    pub reachable: bool,
    pub reached_tick: Option<u32>,   // ALREADY_IN_GOAL→Some(0)；REACHED→Some(t)；未达→None
    pub horizon: u32,                // = Goal.params["horizon"] ∈ [1,60]
    pub ticks_simulated: u32,        // 0..=horizon
    pub final_x: i64, pub final_y: i64, pub final_z: i64,
    pub reason: CanonStr,            // ALREADY_IN_GOAL | REACHED | HORIZON_EXCEEDED
}
```

约束与错误映射（`impl SemanticApi for Contract`）：

| 方法 | 检查顺序 | 错误 |
|---|---|---|
| `actor_state(actor)` | 节点存在 → 类型为 `Actor` → 参数完整 | 不存在 → `ERR_NODE_NOT_FOUND`；类型不符/参数缺失 → `ERR_PARAM_TYPE` |
| `reach(actor, goal)` | actor 存在 → 类型为 Actor；goal 存在 → 类型为 Goal；`horizon ∈ [1,60]`；rollout | `ERR_NODE_NOT_FOUND` / `ERR_PARAM_TYPE` / rollout 溢出 → `EVAL_ERROR` |

- 两者**不消费预算、不写事件、不落盘、不改变 hash**；`check_no_mut_world.sh` 扫描范围新增 `semantic.rs`（零 `&mut World`）。
- `support_box` 取法：`Box` 按 `NodeId` 升序，取首个"footprint 与 Actor footprint 相交且 `top == z`"的 Box；`grounded = support_box.is_some()`。
- `reach` 的 rollout 语义见 docs/42 §3.3/§3.4 与 docs/41 §4.4：第 0 步判 Goal 含 Actor 底部中心 `(x,y,z)`；后逐步应用有效 `MoveRule`（仅世界 Actor 数==1）；不应用 pending；`reason`：第 0 步命中 `ALREADY_IN_GOAL`、第 t∈[1,horizon] 步命中 `REACHED`、均未命中 `HORIZON_EXCEEDED`；`final_*` 为 rollout 结束时的 Actor 位置；`ticks_simulated` = 命中步数或 `horizon`。

### 2.2 `ValidationApi`（签名不变，规则集扩展）

```rust
pub trait ValidationApi {
    fn validate(world: &World) -> Result<Vec<ValidationResult>, VlimoError>;
    fn validate_rule(world: &World, rule: &CanonStr) -> Result<ValidationResult, VlimoError>;
}

pub const RULES_V01: &[&str] = &["acyclic", "no_dangling_port", "no_detached_state"];
pub const RULES_P2:  &[&str] = &["reach_goal", "actor_supported", "no_penetration", "goal_grounded"];
```

- `validate(world)`：恒执行 `RULES_V01`（顺序固定）；**当且仅当** `has_p2_nodes(world)` 为真时追加 `RULES_P2`（顺序固定，共 7 条）。`has_p2_nodes` = 已应用节点中存在 `kind ∈ {Box, Actor, MoveRule, Goal}`（pending 未应用不计）。
- `validate_rule(world, rule)`：接受 7 个名字之一；其它 → `ERR_SCHEMA_INVALID`（与 v0.1 一致）。规则 ∈ `RULES_P2` 且 `!has_p2_nodes(world)` → `FAIL` + `detail = "not_applicable"`（**不报错**）。
- `ValidationResult` 结构不变：`{ rule: CanonStr, result: ValidateResult, detail: Option<CanonStr> }`；`PASS` 时 `detail = None`。
- **不写事件**（保持纯函数、事件条数不变，docs/41 A-41-02）。

### 2.3 其余契约面

| 面 | P2 改动 |
|---|---|
| `CommandApi`（`submit/submit_batch/contains_cmd`） | 签名不变；`validate_command` 追加版本准入 + 参数约束（docs/42 §4.2/§3.1） |
| `QueryApi`（`state/result/hash/graph/node_list/events/audit`） | 签名不变；`node_list` 的 `kind` 字符串按 `NodeType::code_name()`（`move` 等） |
| `SnapshotApi`（`save/list/restore/replay`） | 签名不变；`restore` 追加版本相等校验（docs/42 §4.2-4） |
| `EvalApi`（`eval/step`） | 签名不变；底层收敛到 `vibeloom_eval::tick_once`（docs/41 §4.3） |

---

## 三、验证规则语义与 `detail` 词表（一次写死）

| 规则名 | 对应 | 判定 | PASS | FAIL `detail`（按优先级） |
|---|---|---|---|---|
| `acyclic` | v0.1 | 依赖图无环 | 无环 | 既有文案 |
| `no_dangling_port` | v0.1 | 输入端口边完整 | 全完整 | 既有文案 |
| `no_detached_state` | v0.1 | 边端点/资源引用有效 | 有效 | 既有文案 |
| `reach_goal` | SQ-01 | 唯一 Actor + 每个 Goal 的 rollout 可达（§2.1 语义） | 全部 Goal `reachable=true`；**0 个 Goal → PASS（空真）** | ① 无 Actor → `no_actor`；② Actor 数 >1 → `actor_count=<N>`；③ `MoveRule` 按 `NodeId` 升序首条绑定无效 → `invalid_binding:<move_id>`；④ 按 `NodeId` 升序首个未达 Goal → `not_reached:<goal_id>:<reason>`；⑤ rollout 溢出 → `overflow` |
| `actor_supported` | SQ-02 | 唯一 Actor：存在 `Box` 满足 `top == z` 且 footprint 相交 | 存在 | ① 无 Actor → `no_actor`；② Actor 数 >1 → `actor_count=<N>`；③ 无支撑 → `unsupported:z=<z>` |
| `no_penetration` | SQ-03 | 每个 Actor 的 AABB 与任意 `Box` **开区间**无相交 | 无穿透（0 个 Actor → PASS） | 按 Actor `NodeId` 升序、Box `NodeId` 升序首个命中 → `penetration:<box_id>` |
| `goal_grounded` | SQ-04 | 每个 `Goal`：`z` 等于某 `Box` 的 `top`，且 Goal 中心 `(x + (sx>>1), y + (sy>>1))` 落在**该 Box** footprint 内（左闭右开） | 全部 Goal 满足 | ① 无 Goal → `no_goal`；② `NodeId` 升序首个不满足 → `goal_not_on_support:<goal_id>` |

- `reason` 词表（`reach_goal` detail 内）：`ALREADY_IN_GOAL | REACHED | HORIZON_EXCEEDED`。
- 溢出映射差异：`validate` 内 rollout 溢出 → `FAIL("overflow")`；`query reach` 溢出 → 立即 `Err(EVAL_ERROR)`。
- 显式 `--rule <name>`：只返回该规则 1 条结果；P2 规则无 P2 节点 → `FAIL("not_applicable")`。

`validate` 输出（`results[]` 形状兼容；FAIL 追加 `detail`）：

```jsonc
// 全过 (exit 0)  —— P2 世界 7 条
{ "ok": true, "code": "VALIDATE_OK", "data": {
    "results": [
      {"rule":"acyclic","result":"PASS"},
      {"rule":"no_dangling_port","result":"PASS"},
      {"rule":"no_detached_state","result":"PASS"},
      {"rule":"reach_goal","result":"PASS"},
      {"rule":"actor_supported","result":"PASS"},
      {"rule":"no_penetration","result":"PASS"},
      {"rule":"goal_grounded","result":"PASS"}
    ], "all_passed": true }, "error": null }
// 有失败 (exit 4)
{ "ok": false, "code": "VALIDATE_FAIL", "data": {
    "results": [
      {"rule":"acyclic","result":"PASS"}, {"rule":"no_dangling_port","result":"PASS"}, {"rule":"no_detached_state","result":"PASS"},
      {"rule":"reach_goal","result":"FAIL","detail":"not_reached:n5:HORIZON_EXCEEDED"},
      {"rule":"actor_supported","result":"PASS"},
      {"rule":"no_penetration","result":"PASS"},
      {"rule":"goal_grounded","result":"FAIL","detail":"goal_not_on_support:n5"}
    ], "all_passed": false }, "error": "VALIDATE_FAIL" }
```

---

## 四、CLI 变更清单

| 命令 | 变更 | 不变 |
|---|---|---|
| `init` | **新增** `--schema-version <1\|2>`（默认 `2`）；非 1/2 → `ERR_SCHEMA_INVALID`(exit 2) | data `{world_id,hash,schema_version}`；已存在 World 拒绝覆盖 |
| `node add` | `--type` 新增 `box\|actor\|move\|goal`；sv=1 + 新类型 → `ERR_SCHEMA_VERSION_UNSUPPORTED`(exit 2)；键集合/值约束 → `ERR_PARAM_TYPE` | 入队 `QUEUED`；data 形状；成本 10 |
| `node set-param` | P2 节点键校验（§3.1 约束）→ `ERR_PARAM_TYPE` | 入队 `QUEUED`；`affected_nodes` |
| `link` | 无结构限制：`--to <move> --input actor` 接受（来源可为任意节点）；`--to <box\|actor\|goal\|const> --input actor` → `ERR_PARAM_TYPE` | 成环拒绝、入队 |
| `step` | 语义：tick 序含规则步进与原子回滚（docs/41 §4.3）；溢出 → `EVAL_ERROR`(exit 1) | data `{ticks,per_tick_hash,final_hash,rng_pos}`；成本 `ticks×2` |
| `query` | `--kind` 新增 `actor_state`、`reach`（见 §4.1） | `state\|result\|slice` 不变；只读 |
| `validate` | 规则集 3→7（条件）；FAIL → `ok=false`、**exit 4**、`data.results` 保留、`detail` 可选键 | `VALIDATE_OK` 形状；未知规则 `ERR_SCHEMA_INVALID` |
| `verify` | `--scenario` 新增 `p2-cross-domain`（§五） | `save-step-restore`、`replay` 不变 |
| `node list` / `graph` / `node remove` / `unlink` / `eval` / `hash` / `events` / `audit` / `snapshot *` / `replay` | 无接口变更（`kind` 字符串按 `code_name()` 输出 `move` 等） | 全部 |

### 4.1 `query` 新取值契约

| `--kind` | `--target` 语法 | 调用 | 成功 data（`QUERY_RESULT`） | 错误码 |
|---|---|---|---|---|
| `actor_state` | 单个 `NodeId`（含 `:` → `ERR_PARAM_TYPE`） | `SemanticApi::actor_state` | `{ "x":1000,"y":500,"z":400,"radius":200,"height":800,"grounded":true,"support_box":"n2" }`（无支撑时 `"support_box":null`） | `ERR_NODE_NOT_FOUND`、`ERR_PARAM_TYPE`（类型不符/格式非法） |
| `reach` | `<actor_id>:<goal_id>`（`split_once(':')`，两段均非空，否则 `ERR_PARAM_TYPE`） | `SemanticApi::reach` | `{ "reachable":true,"reached_tick":1,"horizon":3,"ticks_simulated":1,"final_x":1500,"final_y":500,"final_z":400,"reason":"REACHED" }`（未达时 `"reached_tick":null,"reason":"HORIZON_EXCEEDED"`） | `ERR_NODE_NOT_FOUND`、`ERR_PARAM_TYPE`、`EVAL_ERROR` |
| 其它 | 任意 | — | — | `ERR_SCHEMA_INVALID`（既有） |

- 只读保证：`query`/`validate` 前后 `world.bin` 字节不变、`hash` 不变、`events.log` 条数不变、退出码仅由 code 决定（`QUERY_RESULT`/`VALIDATE_OK` → 0）。
- `query --kind reach` 不要求世界 Actor 数 == 1（显式指定 actor）；但 rollout 的**移动**仍受"唯一 Actor"约束（多 Actor 世界不移动），与 SIM 一致；需要唯一性判定请用 `validate --rule reach_goal`。

### 4.2 错误码 / 退出码新增项

| code | disc | 退出码 | 触发 |
|---|---|---|---|
| `ERR_SCHEMA_VERSION_UNSUPPORTED` | 17 | 2 | `init --schema-version` 取值越界；加载 sv∉{1,2} 的 World/快照；sv=1 世界 `node add` P2 节点；`restore` 版本不等 |
| `ERR_PARAM_TYPE` | 3 | 2 | P2 参数键集合/约束不符；`set-param` 越界；query 类型不符/目标格式非法；`link --to <box> --input actor` |
| `EVAL_ERROR` | 14 | 1 | 规则步进/求值 i64 收窄溢出（tick 原子回滚） |
| `VALIDATE_FAIL` | 8 | **4** | `validate` 有 FAIL（`ok=false`，`data.results` 保留） |

---

## 五、`verify --scenario p2-cross-domain` 场景契约

**性质**：自包含确定性场景，CI 硬门禁。在**独立临时目录**（`std::env::temp_dir()/vloom_verify_p2_<pid>_<randless 固定后缀>`）中构造 World，**不读取、不修改 `--world`** 指向的目录；结束清理临时目录。失败不写原工作区。

**脚本（内部按序执行，全部走契约面，不走 CLI 子进程）**：

| 步 | 动作 | 断言（TBD 常量见 §六） |
|---|---|---|
| 1 | `init(sv=2, seed=0)` | `hash == GH-02`（`0x19e525c1…b984`） |
| 2 | 提交 5 条 `NodeAdd`（box n1/n2、actor n3、move n4、goal n5，参数同 docs/40 §4.1） | 均 `PENDING` |
| 3 | `step 1`（tick=1） | 末 tick hash `== GH-P2-01`；`actor_state(n3) == (500,500,200)`、`grounded=true`、`support_box=n1`（z=200 == n1.top）；规则因未绑定不移动 |
| 4 | `link n3→n4 (input=actor)` | `PENDING` |
| 5 | `step 1`（tick=2） | 末 tick hash `== GH-P2-02`；`actor_state(n3) == {1000,500,400,grounded:true,support:n2}`；`reach(n3,n5) == {reachable:true, reached_tick:1, reason:"REACHED"}` |
| 6 | `validate` | **恰好 7 条**，规则名集合 == `RULES_V01 ∪ RULES_P2`，全 `PASS`；否则场景以 `VALIDATE_FAIL`(exit 4) 失败（RF-P2-04 注入删规则即命中此断言） |
| 7 | `snapshot save("p2-base")` → sid | hash `== GH-P2-02` |
| 8 | `step 1`（tick=3） | hash `== GH-P2-03`；`reach(n3,n5)`：`reachable:true, reached_tick:0, reason:"ALREADY_IN_GOAL"` |
| 9 | `set-param n2.z=300` → PENDING（hash 不变） | `hash == GH-P2-03` |
| 10 | `step 1`（tick=4） | hash `== GH-P2-04`（≠GH-P2-03）；`actor_state(n3) == (2000,500,700)` |
| 11 | `validate`（期望内部失败） | 规则级精确集合：FAIL = `{reach_goal("not_reached:n5:HORIZON_EXCEEDED"), goal_grounded("goal_not_on_support:n5")}`；其余 5 条 `PASS`（不符则 `VALIDATE_FAIL` exit 4） |
| 12 | `reach(n3,n5)` | `reachable:false, reached_tick:null, reason:"HORIZON_EXCEEDED", ticks_simulated:3, final:(3500,500,400)` |
| 13 | `restore(sid)` | `hash == GH-P2-02`（字节级回退） |
| 14 | `step 1`（tick=3 重演） | hash `== GH-P2-03`（DH-01 成立） |
| 15 | 清理临时目录 | — |

**成功输出**（code `REPLAY_MATCH`，exit 0）：

```jsonc
{ "ok": true, "code": "REPLAY_MATCH", "data": {
    "scenario": "p2-cross-domain", "passed": true,
    "expected": "<GH-P2-03 hex>", "actual": "<GH-P2-03 hex>",
    "per_tick_hash": ["<tick1>","<tick2>","<tick3>"] }, "error": null }
```

**失败映射**：哈希/逐 tick 不一致 → `HASH_MISMATCH`(exit 6)，`data={scenario,passed:false,expected,actual}`；规则集或规则级集合不符 → `VALIDATE_FAIL`(exit 4)，`data={scenario,passed:false}`；意外契约错误 → 透传其 code/退出码。

---

## 六、黄金值 `GH-P2-01~04` 回填规程（禁止预填）

**严格禁令**：docs/28 与本系列文档**不预填**数值；实现方不得"以实测值为准"倒推或静默改值。

1. **状态定义（独立 Python 参考脚本的输入，与 Rust 侧逐字段一致）**——统一：`schema_version=2`、`rng_state=0`、`eval_mode=Edit(0)`、`pending={}`（每 tick 后已清空）：

   | 黄金值 | tick | 节点（kind disc + params，规范键序） | 边 |
   |---|---|---|---|
   | `GH-P2-01` | 1 | n1 Box(0,0,0,1000,1000,200)；n2 Box(1000,0,0,1000,1000,400)；n3 Actor(radius=200,height=800,x=500,y=500,z=200)；n4 MoveRule(dx=500,dy=0,step_max=300,fall_dz=100)；n5 Goal(1200,300,400,600,400,100,horizon=3) | 无 |
   | `GH-P2-02` | 2 | 同上，但 n3 x=1000, y=500, z=400 | l1: n3.out → n4.actor |
   | `GH-P2-03` | 3 | 同上，但 n3 x=1500, y=500, z=400 | 同上 |
   | `GH-P2-04` | 4 | 同上，但 n2 z=300（top=700），n3 x=2000, y=500, z=700 | 同上 |

2. **独立脚本**：按 docs/28 §0.1 口径（`SHA256(DOMAIN_SEP ‖ schema_version:LeU32 ‖ postcard(projection))`，标量定长 LE / 容器长度 varint / `CanonStr` = LeU32 长度 + UTF-8 裸字节）对上述 4 个状态各算一次，产出 4 个 hex。
3. **Rust 侧**：`insta` 快照 + 单元断言锁定同一 4 值（`tests/golden_p2.rs`），同时回填 `verify p2-cross-domain` 内常量。
4. **双端一致**（逐字符相等）后才允许回填 docs/28（新增 GH-P2 表，注明生成脚本路径与日期）；不一致 → 阻断，按字段 diff 定位，禁止改公式/改常量凑值。
5. 回归：`GH-01~06`、`GH-E1/E2` 必须同时全绿；`GH-01` 以 `init --schema-version 1` 复现。

---

## 七、确定性 / 只读验收锚点（供测试映射）

| 断言 | 内容 |
|---|---|
| 只读 | `query actor_state` / `query reach` / `validate` 前后：`sha256(world.bin)` 不变、`hash` 值不变、`events.log` 行数不变 |
| 原子 | 注入 `set-param actor.dx=i64::MAX` 后 `step`：`EVAL_ERROR`(exit 1)，`world.bin` 字节不变、无新事件、pending 保留 |
| 顺序 | tick 内顺序固定（docs/41 §4.3）；两条 `MoveRule`（n4、n6）按 `NodeId` 升序生效（T-P2-… 单测） |
| 版本 | sv=1 世界 `node add --type box` → `ERR_SCHEMA_VERSION_UNSUPPORTED`；`restore` 跨版本同码且原 World 字节不变 |
| 禁浮点 | `grep -rn "f32\|f64\|sqrt\|powf\|to_radians" engine/vibeloom-geom/src engine/vibeloom-game/src` 为空 |
| 壁钟 | `grep -rn "SystemTime\|Instant::now\|thread_rng" engine/ cli/ --include=*.rs` 为空 |

---

## 八、待确认项

| 编号 | 项 | 取定 | 需确认方 |
|---|---|---|---|
| A-43-01 | `validate` FAIL：`ok=false`、exit 4、`data.results` 保留（含 `detail`） | 是 | 主理人（对齐 docs/26 §3.4、docs/40 ⑬；docs/28 §3.13 的 `data:null` 以本文为准） |
| A-43-02 | `validate` 的 `detail` 仅 FAIL 出现（PASS 省略该键） | 是 | 主理人（保持 v0.1 PASS 形状逐键一致） |
| A-43-03 | `reach_goal` 无 Goal 时 PASS（空真）；`goal_grounded` 无 Goal 时 FAIL `no_goal` | 是 | 主理人 |
| A-43-04 | `query --kind reach` 显式指定 actor，不要求世界唯一 Actor | 是 | 主理人 |

---

## 九、`GH-P2-01~04` 回填记录（2026-12-21，后端 寇豆码）

按 §六 规程执行完毕（禁止预填、双端一致后才回填）：

1. 参考实现：`scripts/gen_gh_p2.py`（按 §六.1 状态定义 + docs/28 §0.1 编码口径自算；排序键为裸 UTF-8 字节，见 docs/45 C-01）。
2. Rust 侧：`engine/vibeloom-world/tests/golden_p2.rs`（4 条断言 + 实测打印）。
3. 比对：4 个哈希与 4 份 projection 字节（487/536/536/536 B）全部逐字节一致，随后回填：
   `GH-P2-01 0x8d95600e…3e06` / `GH-P2-02 0x8b4bb1f3…ea56` / `GH-P2-03 0x291427c9…d15c` / `GH-P2-04 0x482a5bd8…78b5`（全值与回填表见 docs/28 §七、docs/46 §二）。
4. 常量落点：`cli/vloom/src/commands/verify.rs`（`GH_02` / `GH_P2_01..04`）。
5. 回归：GH-01~06、GH-E1/E2 全部保持；`GH-01` 由 `init --schema-version 1` 复现（docs/44 §七-1）。

### 9.1 §五 step 9 的断言修正（C-07）

`set-param` 入队后 `pending` 在哈希投影白名单内（docs/22 §6 / docs/45 §2.2），故 `hash == GH-P2-03` 不成立；
场景断言改为「**图状态零变更**」（已应用 `n2.z` 仍为 0）。详见 docs/46 C-07。

### 9.2 实现口径补充

| 项 | 取定 |
|---|---|
| `Struct` 归属 | `ActorMove` 定义在 `vibeloom-world::types`（唯一写入口 `apply_actor_moves` 所在 crate），`vibeloom-game::rules::plan_tick` 产出（docs/46 C-08） |
| `ActorState.support_box` | `Box` 按 `NodeId` 升序首个「footprint 相交且 `top == z`」 |
| `validate --rule <SQ-xx>` 且无 P2 节点 | `FAIL("not_applicable")`（exit 4，不报错） |
| `no_dangling_port` | 仅判已声明 `inputs` 的悬空/错位；`MoveRule.actor` 未绑不在此 FAIL（docs/45 C-03） |
| `reach_goal` 判定优先级 | `no_actor` → `actor_count=N` → `invalid_binding:<nid>` → `not_reached:<gid>:<reason>` → `overflow`；0 个 Goal → PASS（空真） |
| `goal_grounded` | 无 Goal → `FAIL("no_goal")`；否则按 Goal `NodeId` 升序首个不满足 → `goal_not_on_support:<gid>` |
