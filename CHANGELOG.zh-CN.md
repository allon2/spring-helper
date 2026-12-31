# 更新日志

## 0.1.1(2026-12-31)

### 新特性

- **自定义 schema URL 预置 LemMinX 缓存** — 打开或保存 `xsi:schemaLocation` 里有自定义命名空间的 Spring XML(如 `http://www.dragon.cn/schema/actor.xsd`)时,插件找到项目自有的 XSD(`META-INF/actor.xsd`,校验 `targetNamespace`)并按 URL 的目录布局写入 `~/.lemminx/cache`。IDE 的 XML 语言服务器随后用本地副本做校验,不再对没有 HTTP 端点的 URL 报 `DownloadProblem: 404 Not Found`。需要可选权限 `fs.write:~/.lemminx/cache`;项目的 `spring.schemas` 映射同样照此预置。
- **Ctrl+点击 schema URL 打开项目的 XSD** — 在 beans XML 里,Ctrl+点击自定义的 `xsi:schemaLocation` URL 跳到项目的 `META-INF/*.xsd`(与缓存预置同一套文件名搜索 + `targetNamespace` 校验)。解析走 definition provider——它的优先级高于编辑器自带的文档链接,点击绝不会打开浏览器,尽管 XML 语言服务器也把这个 URL 下划线为 http 目标。

### 修复

- **definition 不再在中文注释里崩溃** — definition provider 的诊断日志按 `cursor - 20` 字节切片,点击落在多字节字符之后(如 `<!-- 查询工作流信息 -->`)时 panic:`start byte index … is not a char boundary`。现在切片起点回退到最近的字符边界。

## 0.1.0(2026-12-30)

allon2 首个发布版本。基于上游 `aritti.spring-beans` 0.5.0(MIT,© Arnaud RITTI)代码,重命名为 **Spring Helper**(id `allon2.spring-helper`),并针对本地工具链(OpenIDEA 0.1.63/0.1.64,Windows)与大项目场景做了稳定性加固。

### 新特性

- **Search Everywhere 的 Spring Beans 标签页** — 按两次 Shift 打开,按名称、种类(`@Service`、`@Bean`)或类型查找 Bean,Enter 打开声明;每条结果显示种类、类型和文件;大项目先列已索引的,**Show more** 找其余。
- **Spring Beans 窗口停靠右侧** — 仅在 Maven/Gradle 项目显示;**Find Bean** / **Focus in Graph** 聚焦单个 Bean 及其依赖与被依赖者,可选 **2 hops** 扩展。Beans、Graph、Report 三个区块共用一个窗口,记住上次使用的区块。
- **配置检查后台运行** — **Check Spring Configuration** 在可取消的后台任务里跑,不再阻塞界面;Report 结果可重复运行。
- **不活跃 Bean** — 被 `@ConditionalOnProperty`、`@Profile`、`@ConditionalOnMissingBean` 明确关闭的 Bean 显示为**不活跃(条件)**并从注入候选中剔除;`@NoRepositoryBean` 接口不再算作 Bean。
- **注入处的 SpEL 补全与检查** — `@Value`、缓存/事件表达式里的 SpEL 关键字与上下文变量补全,以及注入相关表达式检查。
- **全项目导航、行标与补全** — Bean 导航、行标与补全覆盖整个项目,不再局限于打开的文件;来自宿主文档索引,不受 provider 时间预算限制。
- **多目标行标列表** — 行标图标有多个目标时(如一个注入点多个候选 Bean),点击在图标下弹出 IDE 目标列表;单目标直接跳转。
- **从 XML 引用创建 Bean** — 字面量 `ref` 指向空处时 ⌥⏎ 提供 **Create XML bean for literal reference…**,输入类名、审阅 XML 后添加顶级 Bean。
- **任意大小的文件** — Generate 命令与 XML Bean 意图不再受文件大小限制。
- **更清楚的文案** — 设置标题更短,权限提示说清该允许哪个权限。
- **一次 Refresh 扫全项目** — 大项目扫描作为后台任务运行,可取消;进度条显示进行中。

### 修复(大项目预算安全,3300+ 文件的项目实测)

- **XML class 跳转不再卡死插件** — 点击 `<bean class="…">` 的类名此前可能触发全项目搜索,超出宿主导航通道的硬预算(2 秒),插件被杀重启、反复循环。现在 definition/导航路径走宿主导航预算并给 locator 设 1.5 秒 deadline;超时返回"无目标"而不是崩溃。冷启动类解析走 locator 三层(内存模型 → 持久化清单 → 按需搜索)。
- **document-links 通道不再全项目搜索** — 该通道硬上限 500 毫秒,一次冷搜索(约 501 毫秒)就会杀死插件。现在该通道彻底禁用 `search-text`,只用内存模型与缓存应答。
- **超时返回空而不是崩溃** — 所有 provider 调用有界,预算耗尽返回空结果;2026-12-25 那轮 `plugin call timed out … crashed (1), restarting` 崩溃循环从构造上不可能复现。

### 基础设施

- 用 `openidea-plugin` SDK `v0.1.62` 标签构建(engines `^1.14`);版本线从 0.1.0 重新起号;作者与更新说明改为 allon2。
- `cargo test`:430 个测试(SDK mock host),覆盖逻辑、预算行为、XML 护栏与生成预览。

## 0.1.1 基础设施

- `cargo test`:444 个测试(新增 schema URL 区间提取、URL→XSD 解析与字符边界用例)。
- `plugin.toml` engines 保持 `^1.18`;可选能力新增 `fs.write:~/.lemminx/cache`。
