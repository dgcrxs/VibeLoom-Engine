# VibeLoom / 织界 · F4 Web 只读预览壳（web/）

> 对应 `0.4.0` F4「只读渲染观察者与实时预览」。**只读预览，不是渲染引擎、不是画布编辑器**：无节点/边增删改、无命令提交、无撤销重做、无 AI 建议确认；写控件不渲染到 DOM。视图缩放/平移/选中高亮/当前 t/后端均为外壳私有内存态，不进任何哈希、不回写 World、不落盘。

## 启动

零外部依赖、零构建链（原生 ES Modules + 原生 CSS）：

```bash
# 本地静态服务（Node 22 内置模块）
node web/serve.mjs --port 4173 --host 127.0.0.1
# 或 Python
python3 -m http.server 4173 --directory web
```

浏览器打开 `http://127.0.0.1:4173/`，默认自动加载自带示例场景描述 `tests/fixtures/sample.scene.json`（同源只读 GET）。也可用 `?scene=/tests/fixtures/sample.scene.json` 指定同源路径、`?lang=en` 切换英文文案。

> 纯 `file://` 部署时同源 URL 输入自动隐藏，仅保留「选择 JSON 文件」（docs/64 §8.4）。

## 加载方式（P-01）

1. **选择 / 拖入本地场景描述 JSON**（File API，不发起 fetch）；
2. **同源只读 URL GET**：仅 `new URL(input).origin === location.origin`，`fetch(url, { method: 'GET', credentials: 'omit', redirect: 'error' })`，禁跨站、禁写请求、禁 `data:`/`blob:`/`javascript:`、响应体 ≤ 1 MiB。

加载前按 docs/66 §4.2 执行 14 项门禁（键集合闭合、版本、哈希形态、整数/无浮点、排序键、护栏、反原型污染、`node_id` 白名单、`scene_hash` 本地重算比对）。失败即零副作用：P-05 显示稳定 `code` + 中英双语提示，保持上一有效画面或安全空态。

## 三级确定性降级（P-02 / P-05）

1. `WebGPU`（`navigator.gpu` → `requestAdapter` → `requestDevice`，line-list）
2. `WebGL2`（`getContext('webgl2')`，`gl.LINES`）
3. `SVG DOM` 保底（与 CLI `observe::svg` 同源整数投影算法，全程整数 mm、固定 8 顶点/12 棱序，用 `createElementNS` + 属性白名单）

任一档探测失败或 device/context lost 自动降级一档并在状态栏/P-05 提示；任何环境不白屏。降级不改 `scene_hash` / `source_hash` / 渲染项 / 可见集合。沙盒无 GPU 时 WebGPU/WebGL2 真实像素渲染**未实际验证**，验证的是探测失败 → 降级 → SVG 保底首帧。

## 时间轴（P-03）

按 P3 §2.3 / docs/64 §6.5 用 BigInt 纯函数采样：整数 ms、`t ≥ 0`、排序键 `(t, NodeId UTF-8 字节序)`、左右端夹取、`div_euclid` 逐坐标独立取整、i64 收窄溢出与 `P==T` 退化 → `EVAL_ERROR` 并保持上一有效帧。可见集合复用后端 `frustum.rs` 乘性锥判据。播放/暂停、滑块、逐帧步进、重置 t0 仅更新画面；`t < 0` 或非整数输入拦截并提示 `ERR_PARAM_TYPE`。

## 示例场景描述

`tests/fixtures/sample.scene.json` 严格遵循 docs/65 顶层 11 键 + 28 子字段固定键序、`units.fixed_scale=1000`，紧凑单行 + 末尾一个 LF、无浮点。其中 `source_hash` / `scene_hash` / `frame_hash` / `seq_hash` 为**示例占位值（示意，非 GH-F4 黄金值）**；`scene_hash` 由 `src/scene/hash.js` 按 `VIBELOOM_SCENE_V1` 独立域 canonical 口径自算，保证与加载前自洽校验一致。`tests/fixtures/invalid-schema.scene.json` 为负例测试夹具（缺 2 个顶层键）。

## 自检命令

```bash
node --test web/tests/sampler.test.mjs web/tests/e2e.mjs
```

- `sampler.test.mjs`：SHA-256 / canonical `scene_hash` / 14 项 schema 门禁 / 护栏 / P3 §2.3 采样 / 可见集合 / 线框整数性。
- `e2e.mjs`：Node 22 + Chromium headless CDP，无 GPU 下验证首帧、SVG 回退、元信息、常驻只读徽章、DOM 无写控件、`t<0` 与非法场景拦截、视图缩放不改哈希。

无 GPU 手工验证：

```bash
node web/serve.mjs --port 4173 &
chromium --headless --no-sandbox --disable-gpu --virtual-time-budget=6000 \
  --dump-dom 'http://127.0.0.1:4173/'
# 断言 data-backend="fallback" 与 svg 线框存在（非白屏）
```

## 目录

```text
web/
├── index.html                 单页入口（CSP meta + type="module"）
├── serve.mjs                  Node 原生静态服务（CSP 响应头 + 路径守卫）
├── styles/{tokens,app}.css    docs/10 令牌 + docs/63 追加别名 + 三档断点
├── src/
│   ├── main.js                引导装配 / 顶层错误边界 / 事件
│   ├── loader.js              P-01 文件选择 + 同源只读 GET
│   ├── scene/{constants,schema,hash,scene,sampler}.js
│   ├── render/{backend,webgpu,webgl2,svg}.js
│   ├── projection/wireframe.js
│   └── ui/{components,state}.js
└── tests/{sampler.test.mjs,e2e.mjs,fixtures/}
```

## 与后端同源对齐 / Phase 4 待联调项

- **已对齐**：`src/projection/wireframe.js` 已按 `engine/vibeloom-observe/src/svg.rs` 顶部注释逐元素实现——AABB 并集整数 viewBox（`pad = max(1, span/10)`）、正交沿 Z 投影（`screen_x=px, screen_y=py`）、固定 8 顶点/12 棱序、可见集合取 `frame_summary.visible`；`sampler.test.mjs` 锁定几何回归。
- **待联调**：
  1. 用 CLI `vloom preview` 导出真实 World 的 `scene.json` + `scene.svg` 与 Web 壳交叉比对，按 `GH-F4-02` 验证双端同源（Web 壳保留令牌化描边色，几何与坐标逐元素一致）。
  2. `scene_hash` 重算口径（docs/65 §5.2）需与后端 `vibeloom-observe::hash` 产出的 `GH-F4-*` 黄金值交叉比对；示例 JSON 哈希为示意值，非黄金值。
  3. 时间轴可见集合已在 JS 侧按后端 `frustum.rs::in_view_point` 复刻，联调时用 CLI `frame --at` 交叉断言。
