# Review Notes / 审核说明

Notes for reviewers of this plugin (marketplace submission, security review, code reading) and for users who want to know exactly what the plugin touches before granting permissions.

供审核者（marketplace 提交、安全审查、代码走读）和希望在授权前了解插件行为的用户使用。英文与中文一一对应，中文在下。

---

## English

### Package identity

- **Id / version:** `allon2.spring-helper` / `0.1.0` (version line restarted for the allon2 fork; upstream `aritti.spring-beans` line ended at 0.5.0).
- **Author / publisher:** allon2. Based on the upstream `aritti.spring-beans` 0.5.0 sources (MIT, © Arnaud RITTI); changes by allon2 are also MIT. `LICENSE` retains the upstream notice.
- **API:** `engines.openidea = "^1.14"`; built against the `openidea-plugin` SDK tag `v0.1.62`.
- **Verify before installing:** `openidea-plugin check <package>` reproduces exactly what _Install Plugin from Disk…_ validates (manifest, contributions, SVG sanitiser, component imports/exports).

### What runs and where

The plugin is a single WASI preview 2 component (`dist/plugin.wasm`, Rust, `panic = abort`, `opt-level = s`, stripped). No native binaries, no Java agents, no subprocesses, no network capability, no secrets. It declares:

- **Providers:** `definition`, `line-markers`, `completion`, `code-actions`, `diagnostics`, `injections`, `document-links` (Java, Kotlin, XML), `hover` (Java), `completion` (SpEL).
- **Data-only contributions:** a `spel` language definition, file templates, live templates, menus, a right-docked web view (`web/resources/hub.html` — packaged view, no page scripts), marker icon, settings schema.
- **Commands:** navigation/generation/refactoring actions in the Spring category, all interactive with previews before any write.

### Capability review

| Capability | Required | Why | Review notes |
|---|---|---|---|
| `project.read` | yes | Read source files to find beans, resolve XML `class=` names, run checks | The whole feature set is read-driven; nothing is built, nothing executed |
| `editor.read` | yes | Read the focused editor's buffer (including unsaved text) for providers | Text is processed in-memory only, never persisted |
| `events` | optional | Refresh bean facts when files change on disk | Denied: facts update on open/save/Refresh instead |
| `editor.write` | optional | The Generate … commands and Move Annotation String to Property | Denied: commands warn and change nothing. Granted: every edit is one versioned atomic host edit behind an explicit preview |
| `project.write` | optional | Move Annotation String to Property adding a key to a `.properties` file | Denied: the command warns and changes nothing |
| `storage` | optional | Persist active profiles and a paths-only project inventory | Denied: everything rebuilt in memory per session |

No `net:*`, no `process:`, no `java.agent`, no `agents`.

### Safety properties to verify when reading the code

1. **Text-based analysis only.** Matching is by simple type name over project sources (`src/` in `lib.rs` and `crates/spring-text`). No classpath resolution, no reflection, no evaluation of user code, no SpEL evaluation at runtime.
2. **XML parser guardrails.** `crates/spring-text` enforces: namespace-supported Spring `<beans>` roots only; XML 1.0 NCName rules for qualified names; duplicate expanded attribute names rejected; no DTD/entity/schema fetching (XXE surface closed); limits 512 KiB source / depth 128 / 65,536 events; over-limit sources are dropped, not truncated silently.
3. **Host budgets respected (the main hardening of this fork).** Provider calls are bounded: definition/navigation paths use a 1.5 s deadline inside the host's 2 s hard navigation budget (`DEFINITION_BUDGET` in `src/lib.rs`); the document-links path never issues workspace-wide `search-text` calls (`Locator::set_allow_search(false)`, `src/locator.rs`), because that channel has a hard 500 ms budget where a single cold search (~501 ms) would kill the plugin. Deadline expiry returns "no targets" instead of panicking — the 2026-12-25 crash series (`plugin call timed out … crashed (1), restarting`) cannot recur by construction.
4. **Editor writes are previewed and atomic.** Generate/Introduce/Create/Move commands show the complete resulting source before one versioned atomic edit; action tickets are single-use, source/root/version-owned and bounded to eight pending entries; final conflict checks and Undo belong to the host.
5. **Web view is inert.** The packaged `hub.html` runs no page scripts; every control is a button that asks the plugin to redraw. No `fetch`, no external references, no `eval`.
6. **No telemetry, no phoning home.** The only network touch in the codebase is none — search `host::fetch` yields no uses.

### Known limitations reviewers should not flag as bugs

- Library and auto-configuration beans are invisible (text-based model, no classpath).
- `@ConditionalOn…` conditions are ignored except the clearly-false cases the UI labels.
- Rename/Find Usages of bean names are deliberately not published to the host graph (anchors are declaration-wide, zero-length, or aliases; see README → Technical details → Navigation graph).
- Native embedded SpEL colouring is withheld: the pinned host's embedded-colour path loads only built-in CodeMirror grammars.

### Test coverage

`cargo test` runs 430 tests against the SDK's mock host (logic, budget behaviour, XML guardrails, generation previews). CI-relevant commands:

```sh
cargo test
cargo build --target wasm32-wasip2 --release
cp target/wasm32-wasip2/release/openidea_plugin_aritti_spring_beans.wasm dist/plugin.wasm
openidea-plugin check .
```

---

## 中文

### 包基本信息

- **ID / 版本：** `allon2.spring-helper` / `0.1.0`（allon2 分支版本线从 0.1.0 重新起号；上游 `aritti.spring-beans` 线止于 0.5.0）。
- **作者 / 发布者：** allon2。基于上游 `aritti.spring-beans` 0.5.0 源码（MIT，© Arnaud RITTI）；allon2 的修改同样以 MIT 发布。`LICENSE` 保留上游声明。
- **API：** `engines.openidea = "^1.14"`；用 `openidea-plugin` SDK `v0.1.62` 标签构建。
- **安装前自验：** `openidea-plugin check <包>` 与 IDE 的“从磁盘安装插件”执行完全相同的校验（清单、contribution、SVG 消毒、组件导入/导出）。

### 运行什么、在哪运行

插件是单个 WASI preview 2 组件（`dist/plugin.wasm`，Rust 编译，`panic = abort`，`opt-level = s`，已 strip）。**没有**本地二进制、Java agent、子进程、网络能力、密钥。声明了：

- **Provider：** `definition`、`line-markers`、`completion`、`code-actions`、`diagnostics`、`injections`、`document-links`（Java/Kotlin/XML）、`hover`（Java）、`completion`（SpEL）。
- **纯数据 contribution：** `spel` 语言定义、文件模板、实时模板、菜单、右侧停靠的 Web 视图（`web/resources/hub.html`，打包视图、页面无脚本）、行标图标、设置 schema。
- **命令：** Spring 分类下的导航/生成/重构命令，全部先预览、确认后才写。

### 权限审查表

| 权限 | 必需？ | 用途 | 审核要点 |
|---|---|---|---|
| `project.read` | 是 | 读源码找 Bean、解析 XML `class=`、跑检查 | 全部功能由读取驱动；不构建、不执行任何东西 |
| `editor.read` | 是 | 读当前编辑器缓冲（含未保存文本）供 provider 用 | 文本只在内存处理，不落盘 |
| `events` | 可选 | 磁盘文件变化时刷新 Bean 事实 | 拒绝时退化为打开/保存/Refresh 时刷新 |
| `editor.write` | 可选 | Generate … 命令与 Move Annotation String to Property | 拒绝时命令仅提示、不改文件；授予时每次修改也是预览后的一次宿主原子编辑 |
| `project.write` | 可选 | Move Annotation String to Property 往 `.properties` 加键 | 拒绝时命令仅提示、不改文件 |
| `storage` | 可选 | 持久化激活 profile 与“仅路径”的项目清单 | 拒绝时全部内存重建 |

**没有** `net:*`、`process:`、`java.agent`、`agents`。

### 代码走读时应验证的安全性质

1. **纯文本分析。** 按简单类型名在项目源码上匹配（`src/lib.rs`、`crates/spring-text`）。无类路径解析、无反射、不执行用户代码、运行时不求值 SpEL。
2. **XML 解析护栏。** `crates/spring-text` 强制：只接受命名空间合法的 Spring `<beans>` 根；限定名按 XML 1.0 NCName 规则校验；拒绝重复展开属性名；**不取** DTD/实体/schema（关闭 XXE 面）；上限 512 KiB 源 / 深度 128 / 65,536 事件；超限源码整份丢弃而非静默截断。
3. **遵守宿主预算（本分支的主要加固）。** Provider 调用全部有界：definition/导航路径在宿主 2 秒硬预算内设 1.5 秒 deadline（`src/lib.rs` 的 `DEFINITION_BUDGET`）；document-links 路径**从不**发起全项目 `search-text`（`src/locator.rs` 的 `Locator::set_allow_search(false)`），因为该通道硬上限 500 毫秒、一次冷搜索（约 501 毫秒）就会杀死插件。超时返回“无目标”而不是 panic——2026-12-25 那轮 `plugin call timed out … crashed (1), restarting` 崩溃从构造上不可能复现。
4. **编辑器写入先预览、且原子。** Generate/Introduce/Create/Move 命令在唯一一次带版本的原子编辑前展示完整结果源码；动作票据一次性、绑定源/根/版本、最多 8 个待决条目；最终冲突检查与撤销归宿主。
5. **Web 视图无脚本。** 打包的 `hub.html` 不跑页面脚本；每个控件都是按钮、请求插件重绘。无 `fetch`、无外部引用、无 `eval`。
6. **无遥测、不外联。** 代码中没有任何 `host::fetch` 调用。

### 审核者不应误报为 bug 的已知限制

- 库与自动配置的 Bean 不可见（文本模型，无类路径）。
- `@ConditionalOn…` 条件除 UI 明确标注的“显然为假”情形外不评估。
- Bean 名的 Rename/Find Usages **有意**不发布到宿主图（锚点为全声明宽、零长或别名，见 README → Technical details → Navigation graph）。
- 原生嵌入 SpEL 着色有意未启用：锁定的宿主版本嵌入着色路径只加载内置 CodeMirror 语法。

### 测试覆盖

`cargo test` 在 SDK mock host 上跑 430 个测试（逻辑、预算行为、XML 护栏、生成预览）。CI 相关命令：

```sh
cargo test
cargo build --target wasm32-wasip2 --release
cp target/wasm32-wasip2/release/openidea_plugin_aritti_spring_beans.wasm dist/plugin.wasm
openidea-plugin check .
```
