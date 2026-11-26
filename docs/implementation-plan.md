# LightMark 初始实施计划

> 状态：初稿，供评审。本文仅规划实施步骤，不代表已实现任何功能。

## 1. 目标与边界

LightMark 是基于 Tauri 2、Rust 和系统 WebView 的轻量只读文档查看与标记工具。支持查看 Markdown、纯文本、常见代码文件、PDF、DOCX 和可选转换的 DOC；标记数据写入原文件同目录的 `<原文件名>.marks.json` sidecar。原文件永不写回。

首期遵循这些边界：

- 前端采用 Svelte、TypeScript、Vite；不使用 Electron、React、Angular、Monaco 或 CodeMirror。
- 第三方渲染依赖本地打包；按需加载 PDF.js、Mammoth 和代码高亮语言模块，不从 CDN 加载。
- Rust 命令作为文件访问边界；Tauri capability 仅开放所需文件选择和应用命令，不提供任意 shell 执行权限。
- 安装包目标尽量控制在 10 MB 以内。该目标需按操作系统和发布产物分别测量；系统 WebView 不随应用打包不代表所有平台都能达到该体积。
- 先交付可靠的打开、预览、sidecar 持久化与基础标记，再逐步增加格式和锚点恢复能力。

## 2. 建议的模块边界

### 前端

- `src/App.svelte`：三栏工作区、文件选择/文件夹文件列表、当前文件状态和标记列表编排。
- `src/lib/fileTypes.ts`：扩展名分类、支持格式清单和错误提示映射。
- `src/viewers/TextViewer.svelte`：纯文本只读 `<pre>`，以及文本/代码锚点选择和恢复的共用基础。
- `src/viewers/CodeViewer.svelte`：只读代码显示，按扩展名动态载入所需的 highlight.js 核心和语言模块；超大文件提示或采用可视区域渲染策略。
- `src/viewers/MarkdownViewer.svelte`：本地 marked 渲染，代码围栏按需高亮；对 HTML 内容采用安全策略，避免渲染不可信原文中的活动内容。
- `src/viewers/PdfViewer.svelte`：PDF.js worker 与渲染层按需加载，按页渲染；文本层提供选区和可恢复锚点。
- `src/viewers/DocxViewer.svelte`：打开 DOCX 时才加载 Mammoth，将转换结果放入受限预览容器并建立文本指纹锚点。
- `src/marks/anchor.ts`：各格式锚点创建、定位和失效判断；不能恢复的标记作为 orphan 展示。
- `src/marks/store.ts`：sidecar schema、前端状态与 Rust 命令的调用封装。

### Rust / Tauri

- `read_file_bytes`、`read_text_file`：只读访问用户选择的文件；大文件优先走字节读取和前端按需消费，避免不必要的文本复制。
- `write_sidecar`、`read_sidecar`：只针对根据所选源文件路径推导的 sidecar 工作，并校验路径关系；写入使用同目录临时文件、flush/sync 后 rename 的原子替换流程，并处理目标已存在和失败清理。
- `list_supported_files`：枚举用户选择目录中的受支持文件；明确是否递归，首期建议仅列当前目录，避免意外扫描大型目录树。
- `convert_doc_to_docx_optional`：检测本机 LibreOffice 并以无头模式转换到应用临时目录；转换失败、超时或未安装时返回可操作提示，不改写源 DOC。
- Tauri capability 与命令白名单只包含上述所需能力。所有路径在 Rust 侧验证，前端不得传入任意目标路径来覆盖 sidecar 限制。

## 3. 数据与锚点约定

Sidecar 首期 schema 至少包含：

```json
{
  "version": 1,
  "file": "a.pdf",
  "fileSize": 12345,
  "mtime": 1730000000000,
  "marks": []
}
```

每个 mark 包含 `id`、`type`（`highlight` / `note`）、`format`、`color`、`note`、`createdAt`、`updatedAt`、`anchor`；可增加 `orphan` 状态或在加载时计算该状态。版本号用于未来迁移。时间戳单位和编码需在实现前固定，并在 Rust/TypeScript 间一致。

- 文本/代码：`start`、`end`、`prefix`、`suffix`、`textHash`。定位时先验证原范围，再用上下文和文本指纹有限搜索；不唯一或找不到时标 orphan，避免静默错标。
- Markdown：首期采用 Markdown 源文本偏移锚点，标记恢复不依赖 HTML 序列化结构；选择渲染文字时需维护源位置映射。若映射成本过高，则降级为 `textQuote + prefix + suffix` 并明确测试限制。
- DOCX：`textQuote + prefix + suffix`，必要时增加段落索引提示；转换后无法唯一定位则标 orphan。
- PDF：页索引、PDF 页面坐标系中的矩形列表、`textQuote`、`prefix`、`suffix`。需验证 PDF.js viewport 与页面坐标互转，窗口缩放后通过 PDF 坐标重新绘制。
- 文件 `size + mtime` 用于快速检测变更；检测到变化后重新验证锚点。哈希仅在有实际需要时按内容计算，避免每次打开大文件都完整读一遍。

## 4. 分阶段实施顺序

### 阶段 0：接口与体积验证

- 确认 Tauri 2 当前稳定版本、dialog 插件权限/capability 配置和命令调用方式。
- 核对 PDF.js worker、文本层 API、坐标映射与本地 worker 资源打包方式。
- 核对 Mammoth 浏览器构建的动态导入方式、输入格式和输出安全注意事项。
- 选定 highlight.js 模块化导入方式及需要支持的语言映射。
- 用最小生产构建测量基础安装体积，并记录平台、压缩/安装包口径和依赖增量。

上述接口细节需查阅对应官方文档和版本文档后再定稿；若某项无法可靠完成，先使用最小可行替代（如仅支持单文件文本读取、DOC 暂只提示转换、PDF 首期仅查看不标注）。

### 阶段 1：应用骨架与安全文件通路

- 创建 Tauri 2 + Svelte + TypeScript + Vite 工程和最小 capability。
- 完成文件选择、Rust 只读文本/字节命令、扩展名路由、三栏基础布局和不支持格式提示。
- 配置 release 体积选项：`codegen-units = 1`、`lto = true`、`opt-level = "s"`、`panic = "abort"`、`strip = true`。
- 验收：源码确认无原文件写入路径和任意 shell 命令；多平台开发构建通过；启动可打开文本与代码文件。

### 阶段 2：sidecar 与基础标记

- 定义 Rust/TypeScript 共享 schema 和版本行为，实现 sidecar 读取、校验、原子写入与删除标记。
- 在纯文本/代码中实现选择高亮、批注、颜色、标记列表跳转和 orphan 显示。
- 对源文件变更执行 `size + mtime` 检测并复核锚点。
- 验收：模拟写入中断/无效 JSON/sidecar 不存在/权限错误；验证原文件哈希在标记操作前后保持一致；重复保存后 sidecar 可解析且完整。

### 阶段 3：Markdown 与代码体验

- 本地按需加载 Markdown 渲染和 highlight.js 语言模块。
- 实现 Markdown 源位置或文本指纹锚点恢复、代码超大文件保护与常见语言映射。
- 验收：检查依赖没有进入初始加载路径；验证恶意 HTML 不执行；覆盖无语言标记代码块、未知扩展名和长行/大文件。

### 阶段 4：PDF 查看与标记

- 懒加载 PDF.js，验证本地 worker 资源和分页渲染；避免一次性创建所有页的 canvas。
- 实现 PDF 文本层选择、页面坐标矩形保存/恢复、标记点击跳页和 orphan 处理。
- 验收：多页/大文件滚动、缩放、旋转、文本选区跨行、源文件变更等情景；记录 PDF.js 带来的包体与内存变化。

### 阶段 5：DOCX 与可选 DOC 转换

- 首次打开 DOCX 时才加载 Mammoth，将结果放入安全容器并支持文本指纹标记。
- 检测 LibreOffice，提供超时和失败提示，转换产物放临时目录并清理；DOC 转换不覆盖源文件。
- 验收：常见段落、表格、图片和样式降级；无 LibreOffice、转换超时、损坏文件以及转换后标记恢复。

### 阶段 6：打包与发布验收

- 构建 Windows、macOS、Linux release 包，确认平台依赖与 capability。
- 记录安装包大小、冷启动、超大文本/PDF 内存、错误提示和 sidecar 原子性结果。
- 若安装包超过目标，先检查依赖、调试符号、资源和压缩配置；不以移除必要安全检查作为缩减方式。

## 5. 每阶段通用验收清单

- 原文件只读：打开、标记、更新与删除标记后，源文件字节不变。
- Sidecar：文件名为 `<原文件名>.marks.json`；schema 可校验；临时写入失败不会留下半份 JSON。
- 权限：仅通过用户选择和限定 Tauri 命令访问文件；不存在 shell 任意执行入口。
- 锚点：文本移动、内容修改、重复引用和找不到原文时结果可预测；无法恢复则标 orphan，不崩溃、不静默跳到错误内容。
- 依赖：运行时无 CDN；首屏不加载 PDF.js、Mammoth 或所有高亮语言。
- 兼容性：对 Windows WebView2、macOS WKWebView、Linux WebKitGTK 的差异分别构建和手动验收；DOC 转换依赖系统 LibreOffice。
- 体积与性能：按平台记录发布包大小和关键大文件行为，不用单一平台结果代表全部平台。

## 6. 风险与待核验事项

1. **10 MB 目标与格式渲染依赖存在冲突。** PDF.js、Mammoth 和高亮语言会增加资源体积；懒加载降低启动成本，不一定降低安装包体积。阶段 0 需尽早量测，再按平台调整语言集合、PDF 资源和发布目标。
2. **Tauri 文件权限模型需要精确核对。** Dialog 选择路径与自定义 Rust 命令权限的组合依赖 Tauri 2 版本和插件配置；实现前查官方文档并做拒绝未授权路径的测试。
3. **PDF 坐标与文本层选区容易受缩放/旋转影响。** 需依据固定 PDF.js 版本核对坐标转换 API，先做单页验证再扩展。
4. **Markdown 源偏移到渲染文本的映射复杂。** 如果首期无法稳定维护映射，优先使用文本指纹锚点并把歧义标为 orphan。
5. **DOC 转换依赖本机软件。** LibreOffice 不随应用打包；不同版本、路径和文件兼容性需测试，并提供明确的“另存为 DOCX”替代提示。
6. **跨平台原子替换语义有差异。** Rust 写入需在各目标系统验证同目录临时文件、flush/sync、rename 覆盖策略和失败恢复行为。
7. **不可信文档内容可能包含活动 HTML。** Markdown 和 DOCX 预览需明确允许的标签/属性或进行净化，并阻止脚本与外部资源自动加载。

## 7. 计划交付物

- 可运行的 Tauri 2 桌面工程与最小权限配置。
- 文本、代码、Markdown、PDF、DOCX viewer 和可选 DOC 转换流程。
- 原子 sidecar 存储与文本/PDF/DOCX 锚点恢复机制。
- 各平台 release 构建、体积记录和手工验收清单。

下一步建议从阶段 0 开始，固定依赖版本和接口，再按阶段逐项实现与验收；每次只合入当前约定的阶段范围。
