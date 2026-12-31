# What's New

## 0.1.1 (2026-12-31)

### Features

- **Custom schema URLs seed the LemMinX cache** — opening or saving a Spring XML whose `xsi:schemaLocation` names a custom namespace (e.g. `http://www.dragon.cn/schema/actor.xsd`) finds the project's own XSD (`META-INF/actor.xsd`, `targetNamespace` verified) and writes it into `~/.lemminx/cache` under the URL's layout. The IDE's XML language server then validates against the local copy instead of failing with `DownloadProblem: 404 Not Found` for URLs that have no HTTP endpoint. Needs the optional `fs.write:~/.lemminx/cache` permission; `spring.schemas` mappings of the project seed the same way.
- **Ctrl+Click on a schema URL opens the project's XSD** — in a beans XML, Ctrl+Click on a custom `xsi:schemaLocation` URL jumps to the project's `META-INF/*.xsd` (same file-name search and `targetNamespace` check as the cache seeding). The resolution runs through the definition provider, which outranks the editor's own document links — a click never opens the browser, even though the XML language server underlines the URL for its http target.

### Bug fixes

- **Definition no longer crashes inside CJK comments** — the definition provider's diagnostic log sliced `cursor - 20` bytes, which panicked when the click sat after a multi-byte character (e.g. `<!-- 查询工作流信息 -->`): `start byte index … is not a char boundary`. The slice start now walks back to the nearest char boundary.

## 0.1.0 (2026-12-30)

First release by allon2. Based on the upstream `aritti.spring-beans` 0.5.0 code (MIT, © Arnaud RITTI), renamed to **Spring Helper** (id `allon2.spring-helper`) and hardened for the local toolchain (OpenIDEA 0.1.63/0.1.64, Windows) and large projects.

### Features

- **A Spring Beans tab in Search Everywhere** — press Shift twice, find beans by name, kind (`@Service`, `@Bean`) or type, and open their declaration with Enter. Each result shows the kind, type and file. In a large project the tab first lists what is already indexed and **Show more** finds the rest.
- **The Spring Beans window docks on the right** — appears only in Maven or Gradle projects. **Find Bean** / **Focus in Graph** shows one bean with its dependencies and dependents, with an optional **2 hops**. Beans, Graph and Report share one window that remembers the section you last used.
- **Check Spring Configuration runs in the background** — a cancellable background task instead of blocking the UI; Report results can be re-run.
- **Inactive beans** — beans switched off by `@ConditionalOnProperty`, `@Profile` or `@ConditionalOnMissingBean` (clearly false from the source) show as **inactive (condition)** and drop from injection candidates; `@NoRepositoryBean` interfaces are not beans.
- **SpEL completion and checks in injections** — SpEL keyword and context-variable completion in `@Value`, cache and event expressions, plus checks on injection-related expressions.
- **Project-wide navigation, markers and completion** — bean navigation, gutter markers and completion cover the whole project, not only open files, from the host's document index without the provider time budget.
- **A target list behind multi-target gutter icons** — when a gutter icon has several targets (one injection point, several candidate beans), clicking opens the IDE's target list under the icon; with one target it jumps straight there.
- **Create Bean from an XML reference** — when a literal `ref` points nowhere, ⌥⏎ offers **Create XML bean for literal reference…**: type the class name, review the XML, and a new top-level bean is added.
- **Files of any size** — the Generate commands and XML bean intentions no longer refuse large files.
- **Clearer copy** — shorter setting titles, and permission messages that name the permission to allow.
- **One Refresh scans the whole project** — a large project scans as a cancellable background task with visible progress.

### Bug fixes (budget safety on large projects, tested on a 3,300+ file project)

- **XML class navigation no longer kills the plugin** — clicking a `<bean class="…">` name used to trigger a project-wide search that exceeded the host's navigation channel hard budget (2 s), so the plugin was killed and restarted in a loop. The definition/navigation path now stays within the host's navigation budget with a 1.5 s locator deadline; timeouts return "no targets" instead of crashing. Cold class resolution goes through the locator's three layers (in-memory model → persisted inventory → on-demand search).
- **The document-links channel no longer searches the project** — that channel has a hard 500 ms budget where a single cold search (~501 ms) killed the plugin. It now never issues `search-text` and answers from the in-memory model and caches only.
- **Timeouts return empty instead of crashing** — every provider call is bounded; an exhausted budget returns empty results. The 2026-12-25 `plugin call timed out … crashed (1), restarting` crash loop cannot recur by construction.

### Infrastructure

- Built against the `openidea-plugin` SDK tag `v0.1.62` (engines `^1.14`); the version line restarts at 0.1.0; author and change notes switch to allon2.
- `cargo test`: 430 tests against the SDK's mock host, covering logic, budget behaviour, XML guardrails and generation previews.

## 0.1.1 infrastructure

- `cargo test`: 444 tests (adds schema URL span extraction, URL→XSD resolution and char-boundary cases).
- `plugin.toml` engines stay `^1.18`; the optional capability list gains `fs.write:~/.lemminx/cache`.
