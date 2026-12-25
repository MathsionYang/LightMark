# LightMark

LightMark 是一款 Windows 桌面文档阅读与标注工具。它以只读方式打开本地文档，将高亮和批注单独保存在源文件旁，便于在不改写原文档的情况下进行审阅和交流。

## 界面与示例

关闭确认框默认执行“保存并关闭”。如果当前有尚未保存的批注草稿，程序会先保存草稿，再退出。

![LightMark 关闭确认框](docs/screenshots/close-confirmation.png)

扫描件示例使用合成内容，可用于说明无文字层 PDF 的页面外观和框选标注场景。

![合成扫描 PDF 示例页](docs/screenshots/synthetic-scanned-pdf-page.png)

## 支持的文件

| 类型 | 扩展名 | 阅读与标注说明 |
| --- | --- | --- |
| 纯文本 | `.txt` | 以 UTF-8 文本读取，支持文本高亮和批注 |
| Markdown | `.md`、`.markdown` | 渲染 Markdown，支持高亮、批注和标题大纲 |
| 代码 | `.js`、`.ts`、`.tsx`、`.jsx`、`.rs`、`.py`、`.go`、`.java`、`.c`、`.h`、`.cpp`、`.hpp`、`.html`、`.css`、`.scss`、`.json`、`.yaml`、`.yml`、`.toml`、`.sh`、`.bash`、`.sql`、`.xml`、`.vue`、`.svelte` 等 | 语法高亮显示，支持代码文本标注 |
| PDF | `.pdf` | 按需读取文件数据并渲染可见页面，支持文本标注和页面框选标注 |
| Word 新格式 | `.docx` | 预览文档内容，识别标题大纲并提供关键词查找 |
| Word 旧格式 | `.doc` | 使用本机 LibreOffice 后台转换为 DOCX 预览 |

文件夹模式只列出所选目录的直接子文件，不递归扫描子目录。单文件打开和最近文件列表也可用于打开支持的格式。

## 功能说明

### 文档阅读

- 支持打开单个文档或文件夹，在左侧文件栏切换当前打开的文件。
- 记录最近打开的文件，可从欢迎页再次打开。
- 原文档以只读方式加载，标注写入旁路 JSON 文件。文件名格式为 `<原文件名>.marks.json`。
- 文本、Markdown 和代码文件按 UTF-8 路径读取。
- PDF 页面按需渲染，大文件按不超过 1 MiB 的范围分块读取，避免单次范围请求超过限制。
- DOCX 侧栏可在“标注”和“大纲”之间切换。点击大纲标题会跳转到文档对应位置。
- DOCX 关键词查找支持结果计数、上一个和下一个匹配项。
- 支持浅色和深色主题、左右侧栏折叠、PDF 缩放以及阅读进度显示。

### 高亮与批注

- 在文本、代码、Markdown、DOCX 和有文字层的 PDF 中选择文字，然后从右键菜单添加高亮或批注。
- 可使用四种预设颜色或自定义颜色。快捷键 `Ctrl+1` 至 `Ctrl+4` 切换预设高亮色。
- 批注关联对应原文，可编辑、删除、搜索和筛选。点击批注可跳回对应内容。
- PDF 标注记录页码和页面坐标，重新打开文件后继续定位。
- 对扫描件或难以选择的 PDF 内容，可在页面上右键并启用“框选标注”，然后拖动选择区域，再添加高亮或批注。
- PDF 批注面板按页分组，便于在长文档中浏览。

### 分享与导入

选择文档后点击“导出分享包”，LightMark 会把原件、可选的 `.marks.json` 标注文件和校验清单打包为 ZIP。接收方在 LightMark 中点击“导入分享包”，程序会验证清单、文件大小和 SHA-256 校验值，再将内容解压到 ZIP 旁的独立目录并打开文档。

导入会创建新的文档副本，不会覆盖已有文件。标注文件在源文档身份信息匹配时恢复到副本旁。

### 窗口关闭

窗口使用应用内标题栏，保留最小化、最大化和关闭按钮。关闭时会显示确认框，“保存并关闭”为默认操作。当前批注草稿会先写入标注文件，写入成功后程序退出。存在空白草稿时，需要先填写内容或选择放弃草稿并关闭。分享包正在处理时，关闭操作会提示等待分享任务结束。

## 快捷键

| 快捷键 | 操作 |
| --- | --- |
| `Ctrl+O` | 打开文件 |
| `Ctrl+B` | 折叠或展开右侧批注栏 |
| `Ctrl+1` 至 `Ctrl+4` | 选择预设高亮颜色 |
| `Ctrl+F` | 在 DOCX 中查找关键词 |
| `Enter` | 在 DOCX 查找框中跳到下一个结果 |
| `Shift+Enter` | 在 DOCX 查找框中跳到上一个结果 |
| `F2` | 编辑当前选中的批注 |
| `Esc` | 关闭搜索或菜单，取消当前弹层 |

## 使用限制

- 扫描版 PDF 若没有文字层，无法直接搜索或划词标注。可使用右键菜单中的页面框选标注。
- 加密、损坏或包含特殊结构的 PDF 可能无法读取。
- DOCX 预览基于 Mammoth 转换，复杂分页、文本框、浮动对象和特殊排版与 Word 中的呈现可能不同。
- DOC 预览依赖已安装的 LibreOffice。转换失败或超时后，可先在文字处理软件中另存为 DOCX。
- TXT、Markdown 和代码文件按 UTF-8 读取，其他编码文件可能出现乱码。
- 分享包中的标注适用于 LightMark。其他 ZIP 工具可以查看其中的文档和 JSON 文件，但不能提供 LightMark 的标注跳转体验。

## 开发与构建

### 环境要求

- Node.js 20.19+ 或 22.12+
- Rust stable 工具链
- Windows 构建需安装 Visual Studio C++ Build Tools 和 WebView2 Runtime
- 预览 `.doc` 文件需额外安装 LibreOffice

### 常用命令

```powershell
npm install
npm run tauri dev
npm run check
npm test
cargo test --manifest-path src-tauri/Cargo.toml
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
npm run verify:bundle
npm run tauri build
```

Windows 安装包输出到 `src-tauri/target/release/bundle/`。NSIS 安装程序位于 `nsis/`，MSI 安装包位于 `msi/`。
