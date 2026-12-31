# Spring Helper

[![OpenIDEA](https://img.shields.io/badge/OpenIDEA-%5E1.14-blue)](https://github.com/l0ng-ai/openidea)

[OpenIDEA](https://github.com/l0ng-ai/openidea) 的 Spring 框架插件(插件 id:`allon2.spring-helper`,作者 allon2):在 Java、Kotlin 与 Spring XML 文件中查找并跟踪 Spring Bean——从注入点跳到 Spring 实际会注入的 Bean,查看 Bean 被谁使用,输入时即时发现常见的装配错误,并在右侧的 Spring Beans 工具窗口里浏览整个项目的 Bean、依赖图与检查报告。

[简体中文](README.md) · <a href="README.en.md">English</a>

## 功能

### 找到 Spring 会注入的 Bean

- 每个注入点有行标箭头,点击打开匹配的 Bean。
- 注入类型上 Go to Definition 列出全部候选。
- 候选按类型匹配,再按 `@Qualifier`、`@Named`、`@Resource(name)`、`@Primary` 和参数/字段名收窄。
- `List<T>`、`Map<String, T>` 和数组注入所有 `T` 类型的 Bean。
- `Optional<T>`、`ObjectProvider<T>`、`Provider<T>`、`ObjectFactory<T>`、`SortedSet<T>` 注入一个 `T`。
- 一行有多个目标时(如一个注入点有多个候选 Bean),点击行标图标在图标下弹出 IDE 的目标列表;只有一个目标时直接跳转。

覆盖的注入点:

- Bean 的构造器参数。
- `@Autowired`、`@Inject`、`@Resource` 字段与 setter。
- Lombok 构造器填充的 `final` 字段。
- `@Bean` 方法参数。
- Kotlin 主/次构造器与 `lateinit` 属性。
- XML 的 `ref`、`parent`、`depends-on`、`factory-bean`,以及绑定到 Spring `p`/`c` 命名空间的 `p:`/`c:` `*-ref` 属性。

### 查看 Bean 被谁使用

- 每个 Bean 上的行标图标列出接收它的注入点。
- 行标还串联事件发布者与监听者、类与其 XML Bean、`@ComponentScan`/`@Bean` 覆盖。

### 识别哪些 Bean

- 构造型注解类,如 `@Service("name")`、`@Component`。
- `@Bean` 方法,含名称与别名。
- Spring Data 仓库接口。
- XML `<bean>` 定义与 `<alias>` 条目。
- `@Primary`、`@Profile`、`<beans profile>`、`@Qualifier` 都会考虑。

部分 Bean 显示为**不活跃(条件)**并从注入候选中剔除。只在条件从源码即可判定为假时发生:

- 字面量的 `@ConditionalOnProperty`;
- `@Profile` 与单一 `spring.profiles.active` 值比较;
- 存在同类型普通项目组件时的 `@ConditionalOnMissingBean`。

插件判定不了的条件,Bean 保持候选。

### 补全并导航 Bean 名

- `@Qualifier`、`@Named`、`@Resource(name)`、`@DependsOn`、`getBean("…")`、XML 引用、SpEL `@bean` 引用中的 Bean 名可补全可导航。
- XML `class` 属性补全并跳转到项目类。
- `<property name>` 补全并跳转到 setter。
- Scope、profile、`constructor-arg name` 值可补全。

### SpEL 与 AspectJ

- `@Cacheable`、`@CachePut`、`@CacheEvict` 的 key/condition、`@EventListener` 条件、`@PreAuthorize` 风格表达式里的 `#参数` 补全。
- `@Value`、缓存与事件表达式、`@ConditionalOnExpression`、Spring XML 表达式里的 SpEL 关键字与上下文变量补全。
- `@Pointcut`、`@Before`、`@After…`、`@Around` 里:设计器补全、命名切点补全与导航(`inApp()`、`Aspects.inApp()`)、`bean(…)` 里的 Bean 名。

### 跳到相关文件

Go to Definition 跟随这些链接:

- `@Profile`、`@ActiveProfiles`、`<beans profile>` 到 `application-<profile>.*`。
- `@ImportResource`、`@PropertySource`、`<import>` 到同名文件。
- `@ComponentScan`、`<component-scan>` 包到包声明。
- `@Value("${key}")` 到 `application*.properties` 或 `.yml` 里的键。
- beans XML 里 `xsi:schemaLocation` 的自定义 XSD URL(如 `http://www.dragon.cn/schema/actor.xsd`)到项目自有的 `META-INF/*.xsd`——按文件名搜索并校验 XSD 的 `targetNamespace`,点 URL 任意位置跳转,不会打开浏览器。

`META-INF/spring.handlers` 里的类和 `spring.schemas` 里的文件会与项目对照。

### 预置 XML schema 缓存

自定义命名空间的 XSD 往往没有 HTTP 端点,IDE 的 XML 语言服务器(LemMinX)按 URL 下载会报 `DownloadProblem: 404 Not Found`。插件在打开或保存 beans XML 时:

1. 从 `xsi:schemaLocation` 取出自定义 URL(Spring/w3.org 的内置命名空间不动);
2. 在项目里找同名 `META-INF/*.xsd`,校验其 `targetNamespace` 与 URL 的命名空间一致;
3. 把 XSD 写进 `~/.lemminx/cache` 的 URL 目录布局下,并同样预置项目 `spring.schemas` 的映射。

此后该命名空间用本地副本校验,红标消失。需要可选权限 `fs.write:~/.lemminx/cache`;未授权时静默跳过,其余功能不受影响。

### 悬浮提示

- Java `@Bean` 方法名上:Bean 名、别名、返回类型、`@Primary`/`@Profile`/`@Qualifier`。
- 具体 Java 类名上:Bean 名与构造型注解。
- 文档悬浮显示源码声明处的名称、类型、别名、profile、scope 与文档。

### 输入时发现问题

检查在打开、保存、编辑文件时运行,每组可单独开关:

- **字段注入。** `@Autowired`/`@Inject` 字段有警告。⌥⏎ › **使用构造器注入** 添加构造器或扩展现有构造器。
- **代理陷阱。** `@Transactional`、`@Async`、`@Cacheable` 等在 private、final、static 方法上;同类内自调用(默认关)。
- **Bean 定义。** 两个 Bean 共享名称(考虑 profiles 与 `@Conditional*`)、Bean 名大写开头、代理 `@Configuration` 类里的 private/final `@Bean` 方法、`proxyBeanMethods = false` 时的直接 `@Bean` 调用。
- **生命周期方法。** `@Bean(initMethod/destroyMethod)`、`@TestBean(methodName)`、`<bean init-method>` 指向类不存在的方法。
- **调度与异步。** 带参数的 `@Scheduled` 方法;返回值既非 void 也非 Future 的 `@Async`。
- **缓存。** 缺缓存名、SpEL 括号不平衡、`key` 与 `keyGenerator` 并用、`@CacheConfig` 误用。
- **注入注解。** static 成员上的注入、冲突的 `@Autowired` 构造器、setter 之外的 `@Required`。
- **Profiles。** 畸形的 `@Profile` 表达式。
- **AOP。** 不完整的 AOP XML 配置、Spring AOP 不支持的切点设计器。
- **Spring XML。** Bean 类问题、component-scan 过滤器、缺失的 `<import resource>` 文件、不活跃的 `<beans profile>` 块。
- **Kotlin。** kotlin-spring 插件使 `open` 冗余、`pathVariable("x")` 指向不存在的路由路径、可用 `getBean<Foo>()` 时的 `getBean(Foo::class.java)`。
- **未解析引用**(默认关)。项目源码中没有定义的名称与文件。可在设置里开启"对项目源码未定义的名称与文件发出警告"。可能误报,因为库里的 Bean 不可见。

### 在 Spring Beans 工具窗口浏览 Bean

**Spring Beans** 工具窗口(右侧栏)有三个区块,记住上次用的那个:

- **Beans**:每个 Bean 按类型分组,含别名、qualifier、profile、声明的入参。
- **Graph**:谁依赖谁,箭头指向依赖。
- **Report**:**Check Spring Configuration** 或 **Dump Spring Configuration** 的结果;为空时有 **Check Spring Configuration** 按钮。

这些都是从源码读出的事实,不来自运行中的应用。

#### 在图中查找并聚焦 Bean

- 点击 Bean(或选中后按 Enter)只显示该 Bean 及其直接依赖与被依赖者;选 **2 hops** 再扩展一层。再次点击聚焦的 Bean 或 **Open Source** 打开声明。**Show All**(大项目里是 **Clear Focus**)回到全图。
- 点 **Find Bean…** 输入 Bean 名或类型的一部分(不分大小写);Enter 聚焦第一个匹配,图下方列出其余匹配(**N of M beans match**)以便跳转;Escape 或清空搜索恢复。
- **Beans** 区块里右键 Bean 选 **Focus in Graph**。
- 图最多画 400 个 Bean;更大的项目以 **Find a bean to show its neighbours** 起始。状态栏始终显示"显示多少/共多少"。

点 **Refresh** 索引项目。大项目的扫描作为后台任务(**Scanning Spring beans**)运行直到完成,可在任务处取消。运行 **Spring Beans: Reindex Project** 重新开始。

项目根没有 `pom.xml`/`build.gradle` 且找不到 Bean 时,窗口会提示该项目不像 Spring 项目。

### 从 Search Everywhere 查找 Bean

按两次 Shift 打开 **Spring Beans** 标签页:输入 Bean 名、种类(`@Service`、`@Bean`)或类型的一部分,Enter 打开声明。每条结果显示种类、类型和文件;大项目先列已索引的,**Show more** 找其余。

### 选择激活的 profiles

运行 **Change Active Spring Profiles**(Tools 菜单),从 `@Profile`、`<beans profile>`、`application-*.yml`/`.properties` 里发现的 profiles 中选择。重复名与不活跃 profile 检查随后采用你的选择;不选则所有 Bean 都视为激活。

### 生成代码

Java 编辑器右键:

- **Generate Setter Dependency**
- **Generate Constructor Dependency**
- **Generate Autowired Dependency**
- **Generate Event Listener**

每条命令修改前显示完整结果源码;取消预览则文件不变。需要 `editor.write` 权限。

### 重构 Spring XML 与注解

编辑器 ⌥⏎:

- **Introduce bean…** 把匿名内部 XML Bean 变成命名的顶级 Bean;你指定 ID,插件建议唯一 ID 并预览结果。
- **Create XML bean for literal reference…** 为指向空处的 `ref` 新建 Bean;你输入类名并先审阅 XML。
- **Move annotation string to property…** 把字面量注解字符串移入现有 `.properties` 文件;你选文件和键,两个文件的修改都先审阅。

**Move Annotation String to Property** 编辑器命令在光标处做同样的事:把键加进你选的文件、把字符串换成 `${…}` 占位符。需要 `project.write` 和 `editor.write` 权限。

### 模板

- **文件模板**(New 菜单):**Spring Component**、**Spring Service**、**Spring Configuration**、**Spring Boot Application**、**Spring Boot Test**、**Spring Configuration Properties**(Java/Kotlin);**Spring Config (XML)**、**Spring Config with Component Scan (XML)**、**Spring Config with AOP (XML)**。
- **实时模板**:输入缩写后从补全选择。

| 缩写 | Java | Kotlin | XML |
|---|---|---|---|
| `scomp` | `@Component` 类 | `@Component` 类 | |
| `sserv` | `@Service` 类 | `@Service` 类 | |
| `sconf` | `@Configuration` 类 | | |
| `sbean` | `@Bean` 方法 | `@Bean` 函数 | 带 class 的 `<bean>` |
| `sauto` | `@Autowired` 字段 | `@Autowired` 属性 | |
| `sval` | `@Value` 字段 | `@Value` 属性 | |
| `sprops` | `@ConfigurationProperties` 类 | | |
| `slisten` | `@EventListener` 方法 | `@EventListener` 函数 | |
| `ssched` | `@Scheduled` 方法 | | |
| `stest` | `@SpringBootTest` 类 | | |
| `sprop` | | | 带 value 的 `<property>` |
| `spropref` | | | 带 ref 的 `<property>` |
| `sarg` | | | `<constructor-arg>` |
| `simport` | | | `<import resource>` |
| `sscan` | | | `<context:component-scan>` |

## 命令

在 Search Everywhere › Actions(⇧⇧)的 **Spring** 分类下;在 Settings › Keymap 绑键,默认无快捷键。

| 命令 | 作用 | 位置 |
|---|---|---|
| **Spring Beans: Check Spring Configuration** | 检查已索引的项目文件,问题列在 **Report** 区块。 | Tools 菜单 |
| **Spring Beans: Dump Spring Configuration** | 在 **Report** 区块列出项目的 Bean。 | Tools 菜单 |
| **Spring Beans: Change Active Spring Profiles** | 选择 profile 检查使用的 profiles。 | Tools 菜单 |
| **Spring Beans: Generate Setter Dependency** | 向 Java 类添加 setter 注入的依赖。 | Java 编辑器右键 |
| **Spring Beans: Generate Constructor Dependency** | 添加构造器注入的依赖。 | Java 编辑器右键 |
| **Spring Beans: Generate Autowired Dependency** | 添加 `@Autowired` 依赖。 | Java 编辑器右键 |
| **Spring Beans: Generate Event Listener** | 添加事件监听方法。 | Java 编辑器右键 |
| **Spring Beans: Move Annotation String to Property** | 把光标处的注解字符串移入你选的 `.properties` 文件并替换为 `${…}` 占位符,两个修改先审阅。 | Java 编辑器右键 |
| **Spring Beans: Focus Bean in Graph** | 询问 Bean 名或类型,在 **Graph** 区块显示该 Bean 及其邻居。 | 命令面板、Bean 行上的 **Focus in Graph** |
| **Spring Beans: Reindex Project** | 从头重扫项目源码,完成后提示。 | Tools 菜单、Search Everywhere |

## 设置

Settings › Plugins › Spring Helper。每项都是开关。

| 设置 | 键 | 默认 | 作用 |
|---|---|---|---|
| 警告 @Transactional、@Async、@Cacheable 等注解出现在 private、final 或 static 方法上 | `springBeans.checkProxyMethods` | 开 | 代理陷阱警告。 |
| 警告 @Scheduled 方法声明了参数 | `springBeans.checkScheduled` | 开 | `@Scheduled` 检查。 |
| 警告项目中两个 Bean 共享名称 | `springBeans.checkDuplicateNames` | 开 | 重复 Bean 名检查。 |
| 检查 @Configuration 类与 @Bean 方法 | `springBeans.checkConfiguration` | 开 | `@Configuration` 与生命周期方法检查。 |
| 提示显式 Bean 名以大写字母开头 | `springBeans.checkNaming` | 开 | 命名提示。 |
| 警告同类内对代理方法的调用 | `springBeans.checkSelfInvocation` | 关 | 自调用警告。基于文本,可能漏报或误报。 |
| 警告项目源码未定义的名称与文件 | `springBeans.checkUnresolvedReferences` | 关 | 未解析名称与文件路径,仅 **Check Spring Configuration** 报告。可能误报。 |
| 检查 AOP 配置 | `springBeans.checkAop` | 开 | AOP XML 与切点检查。Java `@Aspect` 类仅 **Check Spring Configuration** 检查。 |
| 检查注入注解 | `springBeans.checkInjectionAnnotations` | 开 | 注入注解检查。 |
| 报告畸形的 @Profile 表达式 | `springBeans.checkProfiles` | 开 | `@Profile` 语法检查。 |
| 报告返回值既非 void 也非 Future 的 @Async 方法 | `springBeans.checkAsync` | 开 | `@Async` 返回类型检查。 |
| 检查缓存注解 | `springBeans.checkCache` | 开 | 缓存注解检查。 |
| 检查 Kotlin Spring 用法 | `springBeans.checkKotlinSpringPlugin` | 开 | Kotlin 提示。 |
| 检查 Spring XML | `springBeans.checkXml` | 开 | Spring XML 检查。 |

长标题此处有省略;完整文本在 Settings 与 `settings.schema.json` 里。

## 权限

可选权限在 Settings › Plugins › Spring Helper 里允许前保持关闭。

| 权限 | 用途 | 没有它 |
|---|---|---|
| `events` | 磁盘文件变化时更新 Bean 事实。 | 事实仅在打开/保存文件或点 **Refresh** 时更新。 |
| `editor.write` | **Generate …** 命令与 **Move Annotation String to Property** 修改 Java 源码。 | 命令显示警告,不做任何修改。 |
| `project.write` | **Move Annotation String to Property** 向 `.properties` 文件加键。 | 命令显示警告,不做任何修改。 |
| `storage` | 跨重启记住激活 profiles 与项目文件清单。 | **Change Active Spring Profiles** 无法保存选择;文件清单每次重启在内存重建。 |
| `fs.write:~/.lemminx/cache` | 把项目的自定义命名空间 XSD 预置进 IDE 的 XML schema 缓存(见"预置 XML schema 缓存")。 | 自定义命名空间的 schema 仍按 URL 下载,没有 HTTP 端点时报 404;XSD 跳转仍可用。 |

## 故障排查

| 问题 | 处理 |
|---|---|
| **Spring Beans** 显示"尚未扫描。点 Refresh 查找本项目的 Spring Bean。" | 点 **Refresh**。 |
| **Spring Beans** 窗口或 Tools 菜单的 Check/Dump/Change Active Spring Profiles 缺失 | 这些只在项目根有 `pom.xml`、`build.gradle(.kts)` 或 `settings.gradle(.kts)` 时出现;打开含构建文件的文件夹。 |
| "未找到 Spring Bean。这个项目看起来不是 Spring 项目…" | 没找到 Bean 且根目录没有 `pom.xml`/`build.gradle`。打开模块文件夹,或确认类使用了 Spring 注解。 |
| 显示"扫描未完成"或"并非所有源文件都读了" | 点 **Refresh**。除非在后台任务里取消,扫描会跑到结束。 |
| 提示部分源文件"无法读取" | 文件过大或不是合法 Spring XML。其余 Bean 照常显示;限额见 Technical details。 |
| "Project identity is unavailable." | 检查插件已启用且有所需权限:Settings › Plugins › Spring Helper。 |
| **Report** 显示"此项目还没有配置报告。" | 点 **Check Spring Configuration**,或从 Tools 菜单运行 **Dump Spring Configuration**。报告属于运行它的项目。 |
| 结果显示"部分源码检查"或"扫描未完成" | 在 **Spring Beans** 点 **Refresh**,再点一次 **Check Spring Configuration**。 |
| "添加代码需要 editor.write 权限。在 Settings › Plugins › Spring Helper 允许。" | 允许 `editor.write`。 |
| **Change Active Spring Profiles** 显示"未找到 profiles…" | 添加 `@Profile`、`<beans profile>` 或 `application-<profile>.yml`/`.properties` 文件。 |
| **Change Active Spring Profiles** 保存失败 | 在 Settings › Plugins › Spring Helper 允许 `storage`。 |
| **Generate …** 命令显示"先打开一个 Java 类。"或"打开的文件里没有类。" | 把光标放到项目内的 Java 类里。 |
| ⌥⏎ › **使用构造器注入** 未出现 | 类有多个构造器、有 `@Autowired` setter 或插件解析不了方法体时不提供。 |
| 打开 beans XML 报 `DownloadProblem … 404 Not Found`(自定义命名空间) | 在 Settings › Plugins › Spring Helper 允许 `fs.write:~/.lemminx/cache`,重新打开或保存该 XML 让插件预置缓存;或确认项目里存在同名 `META-INF/*.xsd` 且 `targetNamespace` 与 URL 命名空间一致。 |
| 行标列出的 Bean 不会激活 | 库的 Bean 和多数 `@ConditionalOn…` 条件不评估;请自行核查 Bean 的条件。 |
| 未解析引用的警告是错的 | Bean 可能来自库。关掉"对项目源码未定义的名称与文件发出警告…"。 |

## 限制

- 库与自动配置的 Bean 不可见。
- `@ConditionalOn…` 条件不评估,除了上文明确列出的"显然为假"情形。
- 按简单类型名做文本匹配,无类路径解析。
- 没有运行中的应用上下文,不做运行时 SpEL 求值。
- 不支持 Bean 名的 Rename 与 Find Usages。
- **Generate …** 命令只支持 Java,不支持 Kotlin。
- 悬浮提示只在 Java 上,不支持 Kotlin 与 XML 引用。
- 重构不创建新的 Bean 或配置文件。
- 注解内的 SpEL 尚不着色。

## 技术细节

<details>
<summary>限额、缓存与安全检查</summary>

### 匹配方式

按简单类型名在项目文件间沿类型层次做文本匹配。Kotlin 的 `@Bean fun x() = Foo(…)` 类型是 `Foo`;XML 的 `p:`/`c:` `*-ref` 属性在前缀绑定到 Spring `p`/`c` 命名空间时按 `ref` 跟随。补充导航返回全部已知的歧义目标。

检查基于文本:从非 Spring 包导入的注解和计算出的名称不动,库的 Bean 不可见。Bean 定义注解要求规范的显式 import、精确的全限定注解或可证明的同包所有者;外来的、别名的、未解析的或被源码遮蔽的注解不能制造 Bean 目标、链接、Primary 选择、profile 分组、Resource/Named/Autowired 事实或构造器注入重写。

### 悬浮细节

Java `@Bean` 工厂方法名上,悬浮显示当前源码模型的名称、别名拼写与声明的返回类型,带正向 `@Primary`/`@Profile`/`@Qualifier` 标记(方法 profile 覆盖继承的类拼写);顶级具体类的标识符上显示源码 Bean 名、构造型与拼写。外来的、遮蔽的、动态的、泛型/歧义的或不支持的上下文保持安静或省略未证明的标记。文档 provider 对源码所有的声明显示名称/类型、别名/profile/scope 与文档。

### 导航图

Bean/类型、事件发布/监听、类/XML、覆盖、profile/resource、包链接保存在项目自有的导航图里,与宿主自动的 Find Usages/Rename 图分开。多个目标是全声明宽的、零长的、派生名或别名;这些重命名锚点被有意门控,不发布宿主 Rename/Find Usages 条目,原生语言服务器继续处理其支持的重构。候选目标从当前项目读取(含未保存缓冲)刷新;监听到的变化使缓存文件失效。全项目的 Go to Declaration 与行标也来自宿主的文档索引(Bean 名、别名、qualifier、按类型的注入点),不受 provider 时间预算限制。

一行的 Bean 行标各带一个目标(至多 1000,超出时 tooltip 说明),IDE 将其合并为一个行标图标,点击打开 Choose Mapping Target 列表。目标来自当前文档与缓存的项目模型,文档每次编辑都重算。

### 检查细节

- **使用构造器注入** 在多构造器、有 `@Autowired` setter 或方法体解析失败时不提供。
- **生命周期方法**:有库或 Lombok 生成成员的类、抽象类型、有项目子类型的类型跳过 init/destroy 检查。
- **缓存**:`@Cacheable` key/condition/unless 括号不平衡;`key` 与 `keyGenerator` 并用;无缓存注解的类上的 `@CacheConfig`(Hint)或同时有 `cacheManager` 与 `cacheResolver`;接口上的缓存注解;`@Cacheable` 与 `@CachePut` 并用。
- **重载的自调用**:所有重载都带注解时才报告。
- **XML Bean 类**,`<bean class>` 指向整个层次都在项目里的类时:抽象类;`factory-method` 缺失、非 static 或非 public(Info);`lookup-method`/`replaced-method` 指向缺失或不可覆写的方法;没有构造器能接受的 `constructor-arg` 数目;`@Required` setter 未设置(Info,仅有 `<context:annotation-config>` 或 component-scan 时)。还有 component-scan 过滤器表、缺失的 `<import resource>` 文件(及不是 Bean 文件的 import,Info)、未解析的 `class` 属性(选开,Info)、component-scan 过滤器表达式、不活跃的 `<beans profile>` 块(Hint,在 **Change Active Spring Profiles** 之后)。
- **Kotlin**:冗余 `open` 是 Hint;`getBean<Foo>()` 替换是 Hint。
- **未解析引用**(`springBeans.checkUnresolvedReferences`,默认关):项目 Bean 未定义的 `@DependsOn("name")`;没有任何项目源码的 `@ComponentScan` 包。库与自动配置 Bean 不可见,可能误报。项目声明了 `@SpringBootApplication` 或 `@EnableAutoConfiguration` 时,`@DependsOn` 名只有"项目形"(忽略大小写等于某项目类或 Bean 名)才报告;`@ComponentScan` 只检查前两段(`com.acme`)与项目源码共享的包,带 `basePackageClasses`、占位符或计算值时跳过。
- **选开引用**(同一设置):`@Lookup`、`@Scheduled(scheduler)`、`@MockitoBean`、`@MockitoSpyBean` 名称;`@ImportResource`/`@ContextConfiguration`/`@Sql` 相对路径(相对类所在包)与裸 `@ContextConfiguration` 的默认 `<Class>-context.xml`(Info);`@ImportResource`、`@PropertySource`、`@ContextConfiguration`、`@Sql` 的 `classpath:` 与绝对路径,从 `src/main/resources` 与 `src/test/resources` 读(生成的资源不可见);XML 里 `ref`/`parent`/`depends-on`(Info,文件有 import 时安静)与唯一 `<context:property-placeholder>` classpath 文件里缺失的 `${}` 键。

### XML 解析

XML 检查要求命名空间受支持的 Spring `<beans>` 根(默认、带前缀与旧式无命名空间形式)。保留的 xml/xmlns 重绑定、未绑定/畸形的限定名、外来的根与不完整的 XML 上下文不返回 Spring 诊断。核心 Bean 引用属性要求精确的非限定名(外来前缀的 `x:ref` 不是 Spring 引用)。守卫按 XML 1.0 NCName 规则校验限定名,拒绝重复展开的属性名。命名空间/结构畸形、深度/事件超限或源码过大会移除该文件缓存的 Bean 事实并标记源上下文不完整。普通非 Spring XML 保留源文件导航但不产生 Bean 声明。不取 DTD、实体或 schema。XML 源边界为 512 KiB、深度 128、65,536 个 XML 事件。

### 实时检查

实时检查用 diagnostics provider 处理 Java、Kotlin 与 Spring XML 的未保存文本,配合所属项目缓存的事实。诊断请求不发现文件、不读构建/资源文件、不重建任何东西。无项目访问时用当前文档。当前文档限制 512 KiB,缓存上下文限制 512 文件 / 4,096 模型条目(超出后退回当前文档),至多返回 512 条诊断。生命周期/成员检查只在缓存上下文完整且源类型/成员链建立时运行。跨模块重名检查、依赖构建的 AspectJ/Kotlin 检查、缺失/导入的资源、未解析的 Bean 名/占位符与 Spring 元数据检查留在 **Check Spring Configuration**。

### 源码缓存

Beans/Graph 渲染与 completion/definition/行标 provider 消费项目自有的有界源码缓存:渲染时不发现文件、不读其他编辑器。导航回调拒绝超过 128 KiB 的源码,缓存上下文超过 512 文件时退回当前文档事实。激活时在协作式 100 ms 预算内预热至多八个打开的根;文件打开/保存与过滤后的文件系统批次更新源码事实。读取失败或源码过大移除该文件的陈旧事实并使缺席检查不完整;溢出/时间耗尽的批次丢弃缓存而不是保留截断的事实。

限额:八个保留根、每根 4,096 个清点文件、每源 512 KiB、8 MiB 累计预算、每生命周期批次 256 路径/事件。有可选 `storage` 时,带版本的项目根清单(仅路径,至多八根 / 每根 4,096 路径 / 256 KiB 编码)跨重启持久化并在使用前重读;拒绝时安静退回内存缓存。

### 工具窗口状态

渲染只用缓存,状态显式:冷、源不完整、扫描中与过期快照可见地区分,不能证明 Bean 缺失。显式配置报告标注不完整的清点/检查文件上限,而不是显示干净结果。报告是其显式 Check/Dump 命令的快照,绑定源项目;外项目不能渲染别人的报告,关闭报告所有者会清缓存报告。视图里 **Refresh** 恢复进行中的扫描或重启已完成的,然后在可取消的 IDE 任务里按一秒步长读取(每次进度报告续借调用预算)直到扫描结束。

**Find Bean** 用提示框而非内联搜索框:打包视图不跑页面脚本,每个图控件都是请求插件重绘的按钮。搜索、聚焦 Bean 与深度按 IDE 会话保留,与整个索引匹配而不只 400 个画出的 Bean;聚焦的 Bean 从索引消失时回退全图。

### 生成与重构安全

- **Generate Setter/Constructor Dependency/Autowired Dependency/Event Listener** 在唯一一次带版本的原子编辑前显示完整结果源码与精确项目/路径;取消任何提示源码不变。12 KiB 源上限与共享的 16 KiB 确认上限防止预览被裁剪;统一 CRLF 与 Unicode 源码保留;带版本的 apply 拒绝期间的编辑器变更。
- **Introduce bean…** 提示经过校验的唯一 Bean ID(对清点名称/别名、本地 ID、名称与别名无碰撞建议),预览完整结果 XML,返回一个宿主管理的原子 workspace edit;取消则无 edit。支持的子集:已存在、完整的至多 12 KiB XML 文档,Spring `<beans>` 根,`<property>` 或 `<constructor-arg>` 唯一内容的嵌套匿名 Bean,字面量 ASCII 全限定类名。嵌套 `<beans>`/profile 作用域、继承的本地 `xml:*` 属性、本地命名空间重绑定、带别名的内部 Bean、动态类、DTD、实体引用、畸形 XML 与超过 2,048 个 XML 事件都被拒绝。元素前缀、命名空间声明、Unicode 与 LF/CRLF 保留;宿主变成同命名空间限定的元素加普通 `ref`。
- **Create XML bean for literal reference…** 作用于自闭合 Spring XML property/constructor-arg 上的字面量 `ref` 属性。提示显式全限定类拼写并审阅结果 XML。一个同文件 FileAction 添加与该引用匹配的新顶级 Bean ID;从不替换引用或另一个定义。当前文档已知的 ID 与别名抑制提议。审阅前后都检查新鲜完整的项目源码清点(库/忽略/运行时 Bean 仍未知)。同一命名空间校验器、12 KiB/2,048 事件上限、512 字节路径、字面量 ASCII 全限定名子集与精确预览上限同样适用。
- **Move annotation string to property…** 提供目标/键提示与完整的两文件预览,然后把 Java 与 properties 编辑作为一个宿主 workspace 操作返回。接受一个未转义的字面量注解参数(至多 2 KiB)、POSIX 项目所有的 Java 与已存在 properties 路径(至多 512 字节)、各至多 8 KiB 的源码、新的有界 ASCII 属性键。数组、拼接、占位符、转义 Java 字符串、重复键、转义属性键、续行、BOM/控制字符与混合/仅 CR 行尾被拒绝。已有值的转义保留,新空格/非 ASCII 值获得 properties 转义。不创建新文件。

动作票据限八个待决条目、一次性、绑定源/根/版本;过期或伪造的票据失败。提供/提交的文档路径、文本、版本与精确项目所有者在解析时校验,确认后重读项目可见源码与所有者。精确预览拒绝会超过宿主确认上限的内容而不是裁剪。最终 prepare/apply 冲突检查、原子应用与原生 Undo 归宿主。

### SpEL 语言

一个不关联文件名/扩展名的 `spel` 语言,带有限词法着色器。规范持有的 Java/Kotlin `@Value` 模板体、缓存/事件表达式与 `ConditionalOnExpression` 值发布精确物理 SpEL 范围;受支持且已知命名空间、原始属性字节的 Spring XML property/constructor/shortcut 表达式同样如此。Java/Kotlin 转义、拼接、文本块、Kotlin 字符串模板与实体解码的 XML宁可扣留也不错误重映射。嵌入语言提供关键字与标准 root/this 上下文变量补全。原生嵌入着色暂不可用:锁定的宿主嵌入着色路径只加载内置 CodeMirror 语法,不为注入片段调用插件 SyntaxProvider。无运行时求值、无成员类型推断、无嵌入语言服务器、无表达式感知重构。

### 能力

必需:`project.read`、`editor.read`。可选:`events`、`editor.write`、`storage`、`project.write`、`fs.write:~/.lemminx/cache`(把项目 `META-INF/spring.schemas` 映射的本地 XSD 与 `xsi:schemaLocation` 的自定义 URL 预置进 LemMinX 缓存,消除自定义命名空间的 schema 下载错误)。可选授权降级后插件仍工作,只是没有持久化、编辑器写入或 schema 缓存预置。

### schema 预置与 XSD 跳转

种子路径(`schema_seed`):XML 文件打开/保存事件里,beans 文档的 `xsi:schemaLocation` 解析出 URL 对;内置前缀(`www.springframework.org`、`w3.org`、`urn:`)跳过。每个自定义 URL:`find_files("**/META-INF/<文件名>")` 取至多 8 个候选,读出 XSD(512 KiB 上限)校验 `targetNamespace` 以 URL 命名空间为前缀,首个命中者写入 `cache_path(url)`——`~/.lemminx/cache/http/www.dragon.cn/schema/actor.xsd` 布局,一次失败安静跳过。`spring.schemas` 映射(支持 `=` 与空白分隔、注释、`/` 前缀)按同样路径预置,重复 URL 保留第一条。缓存目录以外的宿主写入被 `fs.write` 范围拒绝,静默降级。

XSD 跳转走 definition provider 入口:光标落在自定义 URL 的字节区间内(与预置同一 `custom` 过滤)即反查项目 XSD,返回文件路径;一次 `find_files` 加一次文件读,受 2 秒导航预算约束。宿主合并时 definition 优先于文档链接,所以点击不会落到 LemMinX 的 http 目标;URL 不在项目里(纯外部依赖)时不拦截,编辑器自身解析照旧。document_links 通道(50 毫秒软超时)不跑反查,只提供 class= 链接——50 毫秒装不下一次全树搜索,这是宿主 2026-12-31 版合并序(LemMinX 链接在前)决定的, schema URL 链接在该通道刻意不发。

### 未实现

- PSI/UAST 检查生命周期、版本感知模块模型、运行时 Bean 上下文、自动外部源/类型解析。
- 通过宿主 Find Usages/Rename 重命名 Bean 锚点(拼写与所有权并非全部可互换)。
- 生成命令里的类路径解析、重复简单类型与有效 Bean 激活;XML 生成里的类型化 DOM/模板生成、类选择、自动装配与运行时校验。
- 创建新 Bean/配置文件、命名空间感知的任意子元素生成、更广的生成覆盖。
- 类型化 Spring XML 与已解析 placeholder-configurer 资源的硬编码属性外化。
- Kotlin 的 Java Setter/Constructor/Autowired/Event Listener 生成;Kotlin/XML 引用悬浮、元注解继承与完整 Bean 文档。

</details>

## 开发

    cargo test
    openidea-plugin build
    openidea-plugin link

## 许可

Copyright 2026 allon2。基于 [MIT](LICENSE) 许可发布;完整许可文本随安装包(`LICENSE`)分发。插件基于上游 [aritti.spring-beans](https://github.com/arnaud-ritti) 0.5.0(MIT,© Arnaud RITTI)构建。
