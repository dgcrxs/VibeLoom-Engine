# VibeLoom / 织界 · OpenAPI 风格映射说明（CLI 即端点）

> 文档编号：29 ｜ 阶段：Phase 2 第二段 · 接口设计 ｜ 产出角色：架构师 高见远
> 依据 Skill：`api.openapi_spec_generator`（按本项目形态做适配）
> 执行模式：**严格模式（strict）** ｜ 范围：本轮 CLI 内核 MVP（v0.1.0）
> 用途：向 Agent / 工具链说明"本项目非 HTTP REST"，并给出 CLI 命令 → OpenAPI 风格端点的映射与调用速查表。

---

## 一、结论：为什么不是标准 OpenAPI HTTP

| 维度 | 标准 OpenAPI 假设 | 本项目实际 |
|---|---|---|
| 传输 | HTTP over 网络 | **本地 CLI 进程**（`vloom`），无网络监听（NFR-07） |
| 认证 | Bearer/OAuth/API Key | 无用户、无鉴权主体；以类型系统与分层为"能力边界"（15 §10） |
| 端点 | `METHOD /path` | 子命令 `vloom <group> <cmd>` |
| 状态码 | HTTP 200/4xx/5xx | 统一 `ok` + `code` + 进程退出码 |
| 请求体 | JSON body | CLI 参数 / Agent 命令对象（27 文档 schema） |
| Schema | OpenAPI `components.schemas` | 复用 27 文档 JSON Schema（Draft 2020-12） |

**因此**：本文不产出可直接喂给 Swagger 的 `openapi.yaml`（那会误导为有 HTTP 服务），而是给出**等价的 OpenAPI 风格映射**：
- CLI 命令 = 逻辑端点（`operationId` + 虚拟 path）
- 契约面 trait = 内部 API（不对外暴露，后端实现契约）
- 统一返回体 / 错误码 / data schema = OpenAPI `components.schemas`（已定义在 27 文档）

> 未来若引入 Web/桌面外壳或服务端，可在内核之上加一层薄 HTTP adapter，**直接复用本文映射与 27 schema**，无需重新设计契约。

---

## 二、映射规则（CLI → OpenAPI 风格）

### 2.1 端点命名

```
vloom <group> <cmd>  →  POST /v1/<group>/<cmd>   （逻辑端点，虚拟）

例：
vloom node add        →  POST /v1/node/add
vloom node set-param  →  POST /v1/node/set-param
vloom snapshot save   →  POST /v1/snapshot/save
vloom hash            →  GET  /v1/hash           （只读用 GET 语义）
vloom node list       →  GET  /v1/node/list
```

- 只读命令（hash/query/events/validate/audit/graph/node list/snapshot list）→ `GET` 语义。
- 变更/落盘命令（init/node add/remove/set-param/link/unlink/eval/step/snapshot save/restore/replay/verify）→ `POST` 语义。
- `operationId` = 命令名转 camelCase（`node add` → `nodeAdd`）。

### 2.2 全局选项 → 公共参数

| CLI 全局选项 | OpenAPI 位置 | 对应 |
|---|---|---|
| `--world <path>` | header 逻辑参数 `X-VibeLoom-World` | World 工作区 |
| `--seed <int>` | query 参数 `seed` | RNG 种子 |
| `--budget <n>` | query 参数 `budget` | 预算覆盖 |
| `--json`/`--pretty` | `Accept` 逻辑头 | 输出形态（默认 JSON） |

### 2.3 返回体映射

- 成功 → `200` + `CliSuccess` schema（27 §1.1）。
- 失败 → `4xx/5xx` + `CliFailure` schema（27 §1.2），CLI 层以 `code` + 退出码表达。
- 所有端点 `data` 字段用 27 §5 `data-schema.json` 对应 schema。

### 2.4 契约面 trait → 内部 API（不对外）

| trait | 内部 API 语义 | 对外命令 |
|---|---|---|
| `CommandApi` | 唯一变更入口（submit/submit_batch） | node add/remove/set-param、link/unlink |
| `QueryApi` | 只读（state/hash/events/audit/graph/node_list） | query/hash/events/audit/graph/node list |
| `ValidationApi` | 纯函数（validate/validate_rule） | validate |
| `SnapshotApi` | 原子快照（save/list/restore/replay） | snapshot save/list/restore、replay |
| `EvalApi` | 求值（eval/step） | eval、step |

> 契约面是**进程内 Rust trait**，不是网络 API；外壳/未来 adapter 只能经它调用，不得直接读写 World（15 §9）。

---

## 三、OpenAPI 风格端点清单（逻辑视图）

| operationId | 虚拟端点 | 方法 | 成功 code | data schema | 错误码（27 §二） |
|---|---|---|---|---|---|
| `init` | `/v1/init` | POST | OK | InitData | ERR_SCHEMA_INVALID, PERSIST_FAIL |
| `nodeAdd` | `/v1/node/add` | POST | QUEUED | QueueData | ERR_NODE_TYPE_UNKNOWN, ERR_PARAM_TYPE, BUDGET_* |
| `nodeList` | `/v1/node/list` | GET | QUERY_RESULT | NodeListData | ERR_NODE_TYPE_UNKNOWN |
| `nodeRemove` | `/v1/node/remove` | POST | QUEUED | QueueData | ERR_NODE_NOT_FOUND, BUDGET_* |
| `nodeSetParam` | `/v1/node/set-param` | POST | QUEUED | QueueData | ERR_NODE_NOT_FOUND, ERR_PARAM_TYPE, BUDGET_* |
| `link` | `/v1/link` | POST | QUEUED | QueueData | ERR_NODE_NOT_FOUND, ERR_CYCLE_DETECTED, BUDGET_* |
| `unlink` | `/v1/unlink` | POST | QUEUED | QueueData | ERR_NODE_NOT_FOUND, BUDGET_* |
| `graph` | `/v1/graph` | GET | QUERY_RESULT | GraphData | ERR_SCHEMA_INVALID |
| `eval` | `/v1/eval` | POST | HASH_OK | EvalData | ERR_NODE_NOT_FOUND, EVAL_ERROR |
| `step` | `/v1/step` | POST | OK | StepData | ERR_TICKS_INVALID, BUDGET_EXCEEDED, EVAL_ERROR |
| `query` | `/v1/query` | GET | QUERY_RESULT | QueryData | ERR_NODE_NOT_FOUND, ERR_SCHEMA_INVALID |
| `hash` | `/v1/hash` | GET | HASH_OK | HashData | （理论不可达） |
| `validate` | `/v1/validate` | GET | VALIDATE_OK/FAIL | ValidateData | VALIDATE_FAIL |
| `events` | `/v1/events` | GET | QUERY_RESULT | EventsData | ERR_SCHEMA_INVALID |
| `audit` | `/v1/audit` | GET | AUDIT_OK | AuditData | ERR_SCHEMA_INVALID, ERR_NODE_NOT_FOUND |
| `snapshotSave` | `/v1/snapshot/save` | POST | SNAPSHOT_OK | SnapshotSaveData | PERSIST_FAIL |
| `snapshotList` | `/v1/snapshot/list` | GET | QUERY_RESULT | SnapshotListData | — |
| `snapshotRestore` | `/v1/snapshot/restore` | POST | RESTORE_OK | RestoreData | RESTORE_FAIL, HASH_MISMATCH |
| `replay` | `/v1/replay` | POST | REPLAY_MATCH | ReplayData | HASH_MISMATCH, ERR_SCHEMA_INVALID |
| `verify` | `/v1/verify` | POST | REPLAY_MATCH | VerifyData | HASH_MISMATCH, NON_DETERMINISTIC_CLOCK_READ |

---

## 四、OpenAPI 风格片段示例（hash 端点）

> 仅作形态示意，非可运行环境定义；schema 引用 27 文档。

```yaml
openapi: 3.0.3
info:
  title: VibeLoom CLI 契约（逻辑映射，无 HTTP 服务）
  version: 0.1.0
  description: 本地 CLI 进程的 OpenAPI 风格视图；实际调用为 vloom 命令行。
paths:
  /v1/hash:
    get:
      operationId: hash
      summary: 输出当前逻辑哈希（只读，确定性黄金值门禁）
      parameters:
        - { name: X-VibeLoom-World, in: header, schema: { type: string } }
      responses:
        "200":
          description: HASH_OK
          content:
            application/json:
              schema:
                allOf:
                  - $ref: '27-cli-success.json#/'
                  - type: object
                    properties:
                      data: { $ref: '27-data-schema.json#/$defs/HashData' }
        default:
          description: CliFailure（code + error）
          content:
            application/json:
              schema: { $ref: '27-cli-failure.json#/' }
components:
  schemas:
    # 全部复用 27 文档：cli-output / error-code / common / data-schema
```

---

## 五、给 Agent 的调用速查表

### 5.1 调用形态（二选一）

**形态 A — CLI 命令行（本轮唯一真实入口）**
```bash
vloom <cmd> [全局选项] [命令选项] --json
# 例
vloom node add --world ./w --type const --params value=5 --json
```

**形态 B — 命令对象（供 Agent 生成/校验，等价于 CLI 参数）**
```json
{ "cmd": "node add", "type": "const", "params": { "value": 5 } }
```
- 生成前用 `27-契约JSON-Schema.md` §4 `command-input.json` 校验。
- 本轮由 Agent 层把命令对象转成 CLI 参数执行；未来 adapter 可直接映射到虚拟端点。

### 5.2 参数速查

| 命令 | 必填参数 | 可选参数 | 成功 code |
|---|---|---|---|
| init | `--world` | `--seed` | OK |
| node add | `--type` | `--params k=v...` | QUEUED |
| node list | — | `--type` | QUERY_RESULT |
| node remove | `--id` | — | QUEUED |
| node set-param | `--id --param k=v` | — | QUEUED |
| link | `--from --to --input` | `--from-port` | QUEUED |
| unlink | `--link` | — | QUEUED |
| graph | — | `--format json\|dot` | QUERY_RESULT |
| eval | — | `--node` | HASH_OK |
| step | `--ticks` | — | OK |
| query | `--kind --target` | — | QUERY_RESULT |
| hash | — | — | HASH_OK |
| validate | — | `--rule` | VALIDATE_OK |
| events | — | `--since --limit` | QUERY_RESULT |
| audit | `--node` 或 `--hash` | — | AUDIT_OK |
| snapshot save | `--tag` | — | SNAPSHOT_OK |
| snapshot list | — | — | QUERY_RESULT |
| snapshot restore | `--id` | — | RESTORE_OK |
| replay | `--commands` | `--to-hash --from-snapshot` | REPLAY_MATCH |
| verify | `--scenario` | `--script` | REPLAY_MATCH |

### 5.3 输出处理规则

1. 先读 `ok`：true 用 `data`，false 用 `code`+`error`。
2. **以 `code` 为准**，不要解析 `error` 文案（文案可变，code 固定）。
3. `data` 结构按命令查 27 §5 data schema。
4. 哈希值形如 `0x` + 64 位小写 hex。
5. 退出码：0=成功；非 0=失败，CI 双重判定（`code` + 退出码）。

### 5.4 典型工作流（Agent 建图并验证）

```bash
vloom init --world ./w --seed 0 --json          # OK, hash=GH-01
vloom node add --world ./w --type const --params value=5 --json   # QUEUED n1
vloom node add --world ./w --type add --json     # QUEUED n2
vloom link --world ./w --from n1 --to n2 --input a --json          # QUEUED l1
vloom step --world ./w --ticks 1 --json         # OK, per_tick_hash[]
vloom eval --world ./w --json                   # HASH_OK, results
vloom hash --world ./w --json                   # HASH_OK, 当前黄金值
vloom validate --world ./w --json               # VALIDATE_OK
vloom snapshot save --world ./w --tag base --json  # SNAPSHOT_OK
vloom verify --world ./w --scenario save-step-restore --json  # REPLAY_MATCH passed=true
```

---

## 六、严格模式补充

### 6.1 风险清单

| 风险 ID | 风险点 | 等级 | 缓解 |
|---|---|---|---|
| R-O01 | 误以为有 HTTP 服务，按 REST 调用失败 | 高 | 本文结论 + 速查表明确"CLI 唯一入口" |
| R-O02 | Agent 解析 error 文案而非 code | 高 | §5.3 规则 + 27 schema 固定 code |
| R-O03 | 未来 adapter 绕过契约面直写 World | 高 | §2.4 内部 API 边界 + 15 §9 |
| R-O04 | 虚拟端点 path 与命令名漂移 | 中 | §三 映射表单一来源（源自 26 §5） |

### 6.2 验证命令（未实际验证）

```bash
vloom hash --json | jq -e '.ok==true and (.code=="HASH_OK")'    # 输出结构
vloom --help                                                     # 命令清单与 §三一致
# 命令对象 schema 校验
ajv validate -s command-input.json -d agent-cmd.json
cargo test -p vibeloom-contract cli_mapping                      # CLI ↔ 端点映射一致性
```

> 当前内核未实现，以上命令**未实际运行**。

### 6.3 回滚 / 验收 / 监控 / 失败处理

- **回滚**：端点映射变更需同步 26/27/28 文档；破坏性变更升版本并保留旧 operationId。
- **验收**：§三映射表与 26 §5 命令清单 1:1；Agent 用速查表可独立完成典型工作流（§5.4）。
- **监控**：未定义 code 出现次数、schema 校验失败率、命令↔端点映射漂移检查。
- **失败处理**：出现未定义端点/code → 视为契约缺陷，阻断合入。
