# VibeLoom / 织界 · 页面与 CLI 功能说明

> 文档编号：05 ｜ 阶段：Phase 1 需求 ｜ 产出角色：产品经理 许清楚
> 依据 Skill：`requirements.page_function_spec` ｜ 执行模式：**严格模式（strict）**
> 职责边界：本文档只写"做什么、什么规则、什么状态"；**具体布局、视觉、线框、交互状态由 UI/UX 设计师承接**。
> 范围：本轮 MVP = CLI 工具 `vloom`（§2~§4）；Web 画布 / 蓝图 / 桌面端为**后续**（§5），明确不在本轮验收。

---

## 一、结论

- **当前判断**：本轮唯一"界面"是 CLI。CLI 是 Agent 契约面的直接消费者，每个命令对应一次契约调用；因此 CLI 命令设计必须忠实映射命令面/查询面/验证面/快照回放面，且所有输出对 Agent 友好（结构化、可解析、退出码明确）。
- **推荐动作**：先定义 CLI 命令清单与输出/状态/异常规则（§2~§4 可开发级别），再给出 Web 画布/蓝图的**功能级**说明（§5，不含视觉细节）供 UI/UX 设计师后续展开。
- **是否阻塞下一步**：否。命令清单可直接作为 CLI 开发输入。
- **最大风险**：CLI 输出格式不统一/不稳定，导致 Agent 解析失败或 CI 无法判定——因此所有输出统一 JSON（可选人类可读模式），退出码统一枚举。

---

## 二、CLI 命令清单（本轮 MVP · 可开发级）

### 2.1 全局约定

| 项 | 规则 |
|---|---|
| 工具名 | `vloom` |
| 通用选项 | `--world <path>`（指定 World 工作区）、`--json`（结构化输出，默认）、`--pretty`（人类可读）、`--seed <int>`（RNG 种子）、`--budget <n>`（命令预算覆盖） |
| 输出格式 | 默认 JSON：`{"ok":bool,"code":"...","data":{...},"error":"..."}`；`--pretty` 输出可读文本 |
| 退出码 | 0=成功；非0=对应 ERR_*（见 06-验收标准.md） |
| 状态副作用 | 只有命令类（init/node/link/set/step/restore...）改状态；查询类（query/hash/events/validate）只读 |
| 生效时机 | 变更类命令进入事务队列，下一 tick 生效；立即生效需显式 `eval`/`step` |

### 2.2 命令表

| 命令 | 作用（对应契约/功能） | 主要参数 | 输出（data） | 状态副作用 | 关联功能 |
|---|---|---|---|---|---|
| `vloom init` | 初始化空 World | `--world <path> [--seed]` | world_id, 初始哈希 | 创建 | FR-01 |
| `vloom node add` | 添加参数化节点 | `--type <type> [--params k=v...]` | node_id | 变更（入队） | FR-02 |
| `vloom node list` | 列出节点 | `[--type]` | nodes[] | 只读 | FR-13 |
| `vloom node remove` | 删除节点 | `--id <node_id>` | removed | 变更（入队） | FR-01 |
| `vloom node set-param` | 改节点参数（触发增量重算） | `--id <node_id> --param k=v` | affected_nodes[], new_hash | 变更（入队） | FR-04 |
| `vloom link` | 建立显式输入依赖 | `--from <node> --to <node> --input <name>` | link_id | 变更（入队） | FR-01 |
| `vloom unlink` | 移除依赖 | `--link <link_id>` | removed | 变更（入队） | FR-01 |
| `vloom graph` | 查看图结构（只读） | `[--format json\|dot]` | nodes[], links[] | 只读 | FR-13 |
| `vloom eval` | 编辑模式增量求值 | `[--node <id>]` | results{}, hash | 触发重算 | FR-04 |
| `vloom step` | 模拟模式推进 N tick | `--ticks <n>` | ticks, per_tick_hash[], final_hash, rng_pos | 变更 | FR-05 |
| `vloom query` | 只读查询状态/结果 | `--kind state\|result\|slice --target <id>` | 切片数据 | 只读 | FR-13 |
| `vloom hash` | 输出当前逻辑哈希 | — | hash | 只读 | FR-06 |
| `vloom validate` | 运行纯函数不变量断言 | `[--rule <name>]` | results[] | 只读 | FR-14 |
| `vloom events` | 查看因果事件日志 | `[--since <seq>] [--limit n]` | events[] | 只读 | FR-08/FR-17 |
| `vloom audit` | 因果审计：为何当前状态如此 | `--node <id>` 或 `--hash <h>` | 因果链 | 只读 | FR-17 |
| `vloom snapshot save` | 保存完整快照 | `--tag <name>` | snapshot_id, hash | 落盘 | FR-07 |
| `vloom snapshot list` | 列出快照 | — | snapshots[] | 只读 | FR-07 |
| `vloom snapshot restore` | 原子恢复快照 | `--id <snapshot_id>` | from, hash, atomic=true | 变更（原子） | FR-07/FR-15 |
| `vloom replay` | 按命令序列回放 | `--commands <file> [--to-hash <h>]` | final_hash, matched | 变更（新 World 或在副本） | FR-15 |
| `vloom verify` | CI 确定性门禁 | `--scenario save-step-restore\|replay [--script <file>]` | passed, expected, actual | 只读/校验 | FR-16/M-16 |

> 命令设计原则：一条命令 = 一次契约调用；参数均为纯数据；只读命令无任何可变引用；变更命令统一走"校验→入队→下一 tick 生效"。

### 2.3 参数与字段规则（关键）

| 参数 | 类型 | 规则 | 错误码 |
|---|---|---|---|
| `--type` | 枚举 | 必须是已注册节点类型 | ERR_NODE_TYPE_UNKNOWN |
| `--param k=v` | 键值对 | 值类型须匹配节点参数签名 | ERR_PARAM_TYPE |
| `--from/--to` | node_id | 须存在；连线不得成环 | ERR_NODE_NOT_FOUND / ERR_CYCLE_DETECTED |
| `--ticks` | 整数 | >0 且 ≤ 上限（可配置） | ERR_TICKS_INVALID |
| `--seed` | 整数 | 决定 RNG 位置，纳入快照 | — |
| `--id`（restore） | snapshot_id | 须存在且未损坏 | RESTORE_FAIL |

---

## 三、CLI 状态与输出规范

### 3.1 命令生命周期状态（CmdStatus）

| 状态 | 含义 | 触发 |
|---|---|---|
| PENDING | 已入队，待下一 tick | 变更命令提交成功 |
| APPLIED | 已原子提交并生效 | tick 推进 |
| REJECTED | 校验失败，未生效 | schema/语义失败 |
| BUDGET_QUEUED | 超预算，延后 tick | 限流触发 |

### 3.2 标准输出结构（JSON）

```json
{
  "ok": true,
  "code": "HASH_OK",
  "data": { "hash": "0xabc...", "tick": 12, "rng_pos": 7 },
  "error": null
}
```

失败示例：

```json
{
  "ok": false,
  "code": "ERR_NODE_NOT_FOUND",
  "data": null,
  "error": "node_id 'n99' 不存在"
}
```

### 3.3 输出可读性规则

- Agent 消费者：依赖 `code` + `data`，字段稳定、不随文案变化。
- 人类消费者：`--pretty` 输出带缩进与中文提示。
- 错误输出统一到 stderr（JSON 仍到 stdout），退出码非0，便于 CI 判定。

---

## 四、CLI 异常与提示（摘要，详见 06/02）

| 场景 | 输出 code | 提示文案 | 退出码 |
|---|---|---|---|
| 命令缺字段/错类型 | ERR_SCHEMA_INVALID | 字段 <path> 缺失或类型错误 | 非0 |
| 未知节点引用 | ERR_NODE_NOT_FOUND | node_id '<id>' 不存在 | 非0 |
| 依赖成环 | ERR_CYCLE_DETECTED | 连线会形成依赖环，已拒绝 | 非0 |
| 超预算 | BUDGET_EXCEEDED | 本 tick 上限 <n>，实际 <m>，已延后 | 非0/告警 |
| 验证失败 | VALIDATE_FAIL | 断言 <name> 失败：<详情> | 非0 |
| restore 失败 | RESTORE_FAIL | 快照无效，原状态未改变：<原因> | 非0 |
| 哈希不一致 | HASH_MISMATCH | expected=<a> got=<b> | 非0 |
| ABI 版本错配 | ABI_VERSION_MISMATCH | expected=<v> got=<v> | 非0 |
| 落盘失败 | PERSIST_FAIL | 无法写入 <path> | 非0 |

> 严格模式：所有错误必须保证"状态零变更或原子不变"，禁止出现"报错但状态已部分写入"的中间态。

---

## 五、未来外壳功能说明（后续 · 不在本轮 MVP）

> 以下为**功能级**说明，供 UI/UX 设计师后续承接信息架构/线框/交互/视觉；本轮不开发、不验收。本角色不定义布局与视觉规格。

### 5.1 Web 无限画布（F-S02 · 后续）

| 项 | 功能说明（做什么/什么规则） |
|---|---|
| 入口 | Web 端主工作区 |
| 核心能力 | 无限平移/缩放；节点可放置于任意坐标；视口与内容分离；状态由内核 World 驱动，画布只是视图 |
| 操作 | 拖动画布、缩放、框选节点、右键菜单（后续细化） |
| 规则 | 画布上的每次编辑最终都转成纯数据命令提交契约面；画布不得持有独立权威状态 |
| 状态 | 加载中 / 编辑中 / 校验中 / 只读回放 |
| 交给 UI/UX | 缩放手感、网格、连线交互、微文案、视觉规范 |

### 5.2 Web 蓝图节点编辑器（F-S03 · 后续）

| 项 | 功能说明 |
|---|---|
| 入口 | 画布中的"蓝图编辑"模式 |
| 核心能力 | 节点卡片展示类型/参数/输入/输出；连线表示显式依赖；参数面板；运行/暂停/逐帧/回退控制 |
| 操作 | 添加节点、连线/断线、改参数、运行、回退到事务节点 |
| 规则 | 连线必须对应图上的显式输入依赖；成环拒绝；改参数触发增量重算并回显哈希；支持对照 02 文档 BR 规则 |
| 状态 | 编辑 / 求值中 / 校验失败（高亮问题节点）/ 回放 |
| 交给 UI/UX | 节点卡片样式、连线视觉、参数控件、状态反馈、错误高亮 |

### 5.3 桌面端外壳（F-S04 · 后续）

| 项 | 功能说明 |
|---|---|
| 入口 | 本地桌面应用 |
| 核心能力 | 复用同一内核与契约面；本地项目管理；离线工作 |
| 规则 | 状态主权仍在内核；外壳仅呈现与提交命令 |
| 交给 UI/UX | 桌面端信息架构、窗口/菜单、与 Web 的一致性 |

### 5.4 领域节点可视化（F-S05 · 后续）

| 项 | 功能说明 |
|---|---|
| 建模节点 | Box/Extrude/Bevel/Boolean 等在蓝图上的呈现与参数 |
| 游戏节点 | Transform/RigidBody/Rule/Trigger |
| 视频节点 | Camera/Keyframe/Compositor + 时间轴 |
| 规则 | 这些只是图上的节点类型，共享内核事务/快照/查询/验证；不得拥有独立世界 |

---

## 六、严格模式补充（CLI 相关门禁）

| 高风险点 | 验收/监控 |
|---|---|
| CLI 输出不稳定导致 Agent 解析失败 | 输出结构 schema 固定；字段稳定；JSON 解析用例 |
| 只读命令误改状态 | 只读命令执行前后哈希必须一致 |
| 错误中间态 | 所有错误路径状态零变更/原子不变 |
| CI 误判 | `vloom verify` 退出码与输出双重判定 |

---

## 七、检查清单

- [x] 是否每个命令有输入/输出/操作/异常 → §2.2 命令表 + §2.3 参数 + §4 异常
- [x] CLI 命令清单为主 → §2~§4
- [x] 未来 Web/蓝图/桌面功能说明 → §5（功能级，不含视觉）
- [x] 是否把后续混进 MVP → 明确标注"后续/不在本轮"
- [x] 职责边界 → 布局/视觉交 UI/UX 设计师

---

## 八、下一步

- **接开发**：§2 命令表 + §3 输出规范可直接实现 CLI。
- **接 UI/UX 设计师**：§5 为其后续设计输入（本轮不要求产出进入 MVP）。
- **接测试**：§4 异常表 + 02 文档 EX 表为测试用例来源。
