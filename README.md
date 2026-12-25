# LightMark

## 本地文档审阅，标注清晰可追溯

LightMark 是一款面向 Windows 的本地文档阅读与标注工具。打开文档即可开始审阅，高亮、批注和定位信息保存在原文件旁，原文始终保持只读。

以下界面展示使用脱敏演示内容，文件名称已遮蔽。

![LightMark 主界面](docs/screenshots/main-window.png)

## 为什么选择 LightMark

- **不改原文**  原文件只读打开，审阅记录以旁路标注文件保存。
- **多格式统一阅读**  TXT、Markdown、代码、PDF、DOCX 和 DOC 在同一个界面中切换。
- **标注随时可回到原文**  点击批注即可定位到原始文字、PDF 页码或框选区域。
- **适合长文档审阅**  PDF 按需加载，DOCX 提供标题大纲和关键词查询。
- **方便交付和协作**  将原件和标注打包为 ZIP，接收方导入后继续查看。

## 界面一览

### 文档阅读与批注

左侧文件栏用于切换文档，中间区域专注阅读，右侧面板集中管理标注。选择文字后右键即可添加高亮或批注，也可以修改、删除、搜索和筛选已有标注。

![LightMark 文档阅读与批注](docs/screenshots/main-window.png)

### DOCX 标题导航与关键词查询

DOCX 文档会自动识别标题层级。点击大纲标题可以跳转到对应位置，`Ctrl+F` 打开关键词查询，结果数量和当前命中项会显示在顶部。

![LightMark DOCX 大纲与搜索](docs/screenshots/docx-outline-search.png)

### PDF 扫描页框选标注

有文字层的 PDF 支持划词标注。扫描件或复杂页面可以从右键菜单进入框选模式，拖动选择区域后添加高亮或批注。

![LightMark PDF 框选标注](docs/screenshots/pdf-region-annotation.png)

### 关闭前保存

关闭窗口时会显示确认框，“保存并关闭”为默认操作。未保存的批注草稿会先保存，完成后退出程序。

![LightMark 关闭确认](docs/screenshots/close-confirmation.png)

## 支持的文件

| 类型 | 支持范围 | 适合的审阅场景 |
| --- | --- | --- |
| 文本 | `.txt` | 需求、记录和日志快速标记 |
| Markdown | `.md`、`.markdown` | 方案、说明文档和知识库审阅 |
| 代码 | `.js`、`.ts`、`.tsx`、`.jsx`、`.rs`、`.py`、`.go`、`.java`、`.c`、`.h`、`.cpp`、`.hpp`、`.html`、`.css`、`.scss`、`.json`、`.yaml`、`.yml`、`.toml`、`.sh`、`.bash`、`.sql`、`.xml`、`.vue`、`.svelte` | 代码检查和配置核对 |
| PDF | `.pdf` | 报告、规范和扫描资料审阅 |
| Word | `.docx` | 标题导航、关键词查询和批注 |
| Word 旧格式 | `.doc` | 通过 LibreOffice 转换后预览 |

## 核心能力

### 只读阅读与旁路标注

高亮和批注写入 `<原文件名>.marks.json`，不会修改原文档。重新打开文件后，标注会根据文字、上下文、页码或页面坐标重新定位。

### PDF 大文件与扫描件

PDF 页面按需渲染，文件范围读取自动分块，避免单次请求超过 1 MiB。文字层 PDF 可划词标注，没有文字层的扫描件可以使用右键菜单中的框选标注。

### DOCX 导航与搜索

DOCX 预览会生成标题大纲，支持点击跳转。`Ctrl+F` 可查找中文、英文和数字关键词，`Enter` 与 `Shift+Enter` 在命中项之间移动。

### 分享包导出与导入

点击“导出分享包”即可将原文件、标注文件和校验清单打包为 ZIP。导入时会校验文件名、大小和 SHA-256，并解压到独立目录，不覆盖已有文件。

### 轻量界面

应用内标题栏保留最小化、最大化和关闭功能，支持浅色与深色主题、左右侧栏折叠、PDF 缩放、阅读进度和快捷键操作。

## 三步开始审阅

1. 点击“打开文件”或按 `Ctrl+O` 选择文档。
2. 选择文字后右键添加高亮或批注。扫描 PDF 使用右键菜单中的“框选标注”。
3. 点击右侧批注回到原文，完成后导出分享包或直接保存并关闭。

## 快捷键

| 快捷键 | 操作 |
| --- | --- |
| `Ctrl+O` | 打开文件 |
| `Ctrl+B` | 折叠或展开右侧批注栏 |
| `Ctrl+1` 至 `Ctrl+4` | 选择预设高亮颜色 |
| `Ctrl+F` | DOCX 关键词查询 |
| `Enter` / `Shift+Enter` | 查看下一个 / 上一个查询结果 |
| `F2` | 编辑当前选中的批注 |
| `Esc` | 关闭搜索、菜单或弹层 |

## 使用提示

- 扫描 PDF 没有文字层时无法直接搜索文字，可使用框选标注。
- 加密、损坏或特殊结构的 PDF 可能无法读取。
- DOCX 复杂分页、文本框和浮动对象的预览效果可能与 Word 不同。
- `.doc` 预览需要安装 LibreOffice。
- 文本、Markdown 和代码文件按 UTF-8 读取。

## 开发者构建

```powershell
npm install
npm run tauri dev
npm run check
npm test
cargo test --manifest-path src-tauri/Cargo.toml
npm run tauri build
```

Windows 安装包输出到 `src-tauri/target/release/bundle/`，包含 NSIS 和 MSI 两种格式。
