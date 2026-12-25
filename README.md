# LightMark

## 下载 Windows 安装包

最新稳定版为 `v0.1.1`，提供 EXE 和 MSI 两种安装包：

- [下载 EXE 安装程序（NSIS）](https://github.com/MathsionYang/LightMark/releases/latest/download/lightmark_0.1.1_x64-setup.exe)
- [下载 MSI 安装包](https://github.com/MathsionYang/LightMark/releases/latest/download/lightmark_0.1.1_x64_en-US.msi)
- [查看 GitHub Releases](https://github.com/MathsionYang/LightMark/releases)

## 本地文档审阅，标注清晰可追溯

LightMark 是一款面向 Windows 的本地文档阅读与标注工具。打开文档即可开始审阅，高亮、批注和定位信息保存在原文件旁，原文始终保持只读。

以下界面展示使用合成演示内容，文档名称已遮蔽。

![LightMark 主界面](https://raw.githubusercontent.com/MathsionYang/LightMark/main/docs/screenshots/main-window.png)

## 为什么选择 LightMark

- **不改原文**  原文件只读打开，审阅记录以旁路标注文件保存。
- **多格式统一阅读**  TXT、Markdown、代码、PDF、DOCX 和 DOC 在同一个界面中切换。
- **标注随时可回到原文**  点击批注即可定位到原始文字、PDF 页码或框选区域。
- **适合长文档审阅**  PDF 按需加载，DOCX 提供标题大纲和关键词查询。
- **方便交付和协作**  将原件和标注打包为 ZIP，接收方导入后继续查看。
- **AI 辅助审阅**  对支持的文字文档生成批注草稿，用户确认后再写入标注。
- **双文档对照**  左右或上下同时查看两份文档，并从按文档分组的大纲定位。
- **拖放快速打开**  从资源管理器拖入支持的文件或文件夹即可打开。
- **最近文件管理**  可逐项选择或全选清理最近记录，不会删除原文件。
- **中英文界面**  顶部语言按钮可在中文和 English 之间切换，并自动记住选择。
- **内置帮助文档**  帮助按钮集中说明格式支持、标注流程、快捷键、分享和常见限制。
- **首次启动引导**  首次打开软件会展示欢迎动画，可切换语言并勾选下次不再显示。

## 界面一览

### 文档阅读与批注

左侧文件栏用于切换文档，中间区域专注阅读，右侧面板集中管理标注。选择文字后右键即可添加高亮或批注，也可以修改、删除、搜索和筛选已有标注。顶部提供导出分享包、AI 审阅和打开第二份文档等入口。

### DOCX 标题导航与关键词查询

DOCX 文档会自动识别标题层级。点击大纲标题可以跳转到对应位置，`Ctrl+F` 打开关键词查询，结果数量和当前命中项会显示在顶部。

![LightMark DOCX 大纲与搜索](https://raw.githubusercontent.com/MathsionYang/LightMark/main/docs/screenshots/docx-outline-search.png)

### PDF 扫描页框选标注

有文字层的 PDF 支持划词标注。扫描件或复杂页面可以从右键菜单进入框选模式，拖动选择区域后添加高亮或批注。

![LightMark PDF 框选标注](https://raw.githubusercontent.com/MathsionYang/LightMark/main/docs/screenshots/pdf-region-annotation.png)

### 双文档对照

打开第二份文档后，可切换左右或上下布局。两个窗格独立滚动，DOCX 和 Markdown 标题会分别显示在右侧大纲中，点击标题跳转到对应窗格。

![LightMark 双文档对照视图](https://raw.githubusercontent.com/MathsionYang/LightMark/main/docs/screenshots/comparison-view.png)

### 拖放打开与最近文件管理

可将受支持的文档或文件夹从资源管理器拖入 LightMark。左侧“最近打开”支持单项选择、全选/取消全选和批量移除历史记录，删除历史不会影响源文件。

### AI 辅助审阅

配置 OpenAI 兼容 API 地址、模型和 API Key 后，可主动发起审阅。系统展示最多 10 条批注草稿，用户勾选确认后才写入标注文件。

![LightMark AI 审阅草稿确认](https://raw.githubusercontent.com/MathsionYang/LightMark/main/docs/screenshots/ai-review.png)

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

### AI 辅助审阅

AI 审阅需要在设置中填写 OpenAI 兼容接口、模型和 API Key。用户主动开始后，当前 TXT、Markdown、代码或 DOCX 文本会用于生成最多 10 条审阅建议。结果先作为草稿预览，勾选后才保存为批注。每次请求最多发送 30,000 个字符。当前不支持把 PDF 内容交给 AI 审阅。

### 双文档对照

可在主文档旁打开第二份文档，选择左右或上下布局。两个窗格分别滚动。右侧 DOCX/Markdown 大纲会按文件名分组并导航到各自窗格。对照窗格用于只读查看和比较内容，PDF 窗格会绘制已有 PDF 标注。

### 分享包导出与导入

点击“导出分享包”即可将原文件、标注文件和校验清单打包为 ZIP。导入时会校验文件名、大小和 SHA-256，并解压到独立目录，不覆盖已有文件。

### 轻量界面

应用内标题栏保留最小化、最大化和关闭功能，支持浅色与深色主题、中英文界面、左右侧栏折叠、PDF 缩放、阅读进度和快捷键操作。

顶部帮助按钮打开完整的双语帮助文档。快捷键提示集中在帮助文档中，界面保持简洁。

AI 设置中的 API Key 保存在本机应用设置中。只有主动开始 AI 审阅时，文档文字才会发送到配置的 API 服务。

## 三步开始审阅

1. 点击“打开文件”或按 `Ctrl+O` 选择文档。
2. 选择文字后右键添加高亮或批注。扫描 PDF 使用右键菜单中的“框选标注”。
3. 点击右侧批注回到原文，完成后导出分享包或关闭程序结束审阅。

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
