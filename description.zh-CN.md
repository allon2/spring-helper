Spring Helper — OpenIDEA 的 Spring Bean 导航与检查插件。

- **找到 Spring 会注入的 Bean** — 每个注入点(构造器参数、`@Autowired`/`@Inject`/`@Resource` 字段与 setter、Lombok 填充的 `final` 字段、`@Bean` 方法参数、Kotlin 构造器与 `lateinit` 属性、XML 的 `ref`/`parent`/`depends-on`/`factory-bean` 及 `p:`/`c:` `*-ref`)有行标箭头,点击打开匹配的 Bean;注入类型上 Go to Definition 列出全部候选,按类型匹配、再按 `@Qualifier`、`@Named`、`@Resource(name)`、`@Primary` 和参数/字段名收窄。`List<T>`/`Map<String, T>`/数组注入所有 `T`;`Optional<T>`/`ObjectProvider<T>`/`Provider<T>`/`ObjectFactory<T>`/`SortedSet<T>` 注入一个。
- **查看 Bean 被谁使用** — 每个 Bean 上的行标图标列出接收它的注入点;行标还串联事件发布者与监听者、类与其 XML Bean、`@ComponentScan`/`@Bean` 覆盖。
- **识别哪些 Bean** — 构造型注解类(`@Service`、`@Component` 等)、带名称与别名的 `@Bean` 方法、Spring Data 仓库、XML `<bean>` 定义与 `<alias>` 条目;`@Primary`、`@Profile`、`<beans profile>`、`@Qualifier` 都会考虑。被源码即可判定为假的 `@ConditionalOnProperty`、`@Profile`、`@ConditionalOnMissingBean` 关闭的 Bean 显示为**不活跃(条件)**并从候选中剔除。
- **补全并导航 Bean 名** — 在 `@Qualifier`、`@Named`、`@Resource(name)`、`@DependsOn`、`getBean("…")`、XML 引用与 SpEL `@bean` 引用里;XML `class` 属性补全并跳转到项目类,`<property name>` 跳到 setter。
- **SpEL 与 AspectJ** — 缓存/事件 key 与 condition 里的 `#参数` 补全,`@Value` 与 Spring XML 表达式里的 SpEL 关键字与上下文变量补全;`@Pointcut`/`@Before`/`@After…`/`@Around` 里设计器与命名切点的补全和导航,以及 `bean(…)` 里的 Bean 名。
- **跳到相关文件** — `@Profile`/`<beans profile>` 到 `application-<profile>.*`,`@ImportResource`/`@PropertySource`/`<import>` 到同名文件,`@ComponentScan` 包到包声明,`@Value("${key}")` 到 `application*.properties`/`.yml` 里的键,Ctrl+点击 beans XML 里自定义的 `xsi:schemaLocation` URL 跳到项目自有的 `META-INF/*.xsd`(校验 targetNamespace)。
- **预置 IDE 的 XML schema 缓存** — 自定义 `schemaLocation` URL 与项目 `spring.schemas` 映射解析到项目的 XSD 并写入 `~/.lemminx/cache`,XML 语言服务器用本地副本校验,不再报 404(可选权限 `fs.write:~/.lemminx/cache`)。
- **输入时发现问题** — 字段注入(带"使用构造器注入"快速修复)、代理陷阱(`@Transactional`/`@Async`/`@Cacheable` 在 private/final/static 方法上)、重复 Bean 名、生命周期方法、`@Scheduled`/`@Async`、缓存注解、注入注解、`@Profile` 语法、AOP、Spring XML 与 Kotlin 检查——每组可单独关闭。
- **Spring Beans 工具窗口**(右侧栏) — 按类型分组的 **Beans**、谁依赖谁的 **Graph**(聚焦 Bean 及其邻居,或按名查找)、可后台运行且可重复的 **Check Spring Configuration** **Report**。
- **Search Everywhere** — **Spring Beans** 标签页按名称、种类或类型查找 Bean 并打开声明。
- **生成与重构** — Generate Setter/Constructor/Autowired Dependency 与 Event Listener、*Introduce bean…*、*Create XML bean for literal reference…*、*Move annotation string to property…*,全部先预览再一次原子可撤销编辑。
- **模板** — 文件模板(Spring Component/Service/Configuration/Boot Application/Boot Test/Configuration Properties,Java 与 Kotlin;三种 Spring XML 配置)与实时模板(`scomp`、`sserv`、`sbean`、`sauto` 等)。
- **大项目预算安全** — XML class 跳转在宿主导航预算内并给 locator 设 deadline,document-links 通道从不发起全项目搜索,超时返回空而不是崩溃;在 3300+ 文件的项目上实测。

要求 OpenIDEA 插件 API 1.14 或更高版本。
