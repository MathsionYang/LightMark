# LightMark 界面优化评估与改造方案

> 评估时间：2026-12-24
> 评估范围：`src/App.svelte`、`src/viewers/*.svelte`、`src/app.html`、`src-tauri/tauri.conf.json`
> 结论：界面显得"简陋"的根因不是功能缺失，而是**缺少设计 token、视觉层级扁平、交互入口单一**。以下按 P0/P1/P2/P3 给出可落地的改造清单。

---

## 1. 总体诊断

| 维度 | 现状（代码证据） | 问题 |
|---|---|---|
| 视觉层级 | 顶栏 62px 只有一个 logo；面板字号 10–11px；颜色硬编码 `#9299a6` `#edf1ff` `#dc6666` 等 | 看不出主次，小字费眼，换主题需全局替换 |
| 颜色体系 | 仅 5 个 CSS 变量，`.selection-menu` `.note-dialog` 直接写 `background: white` | 无法做暗色模式，高亮色与 UI 主色混用 |
| 布局 | 三栏固定 `224px / 1fr / 250px`，不可折叠拖拽；`html { min-width:760px }` 而窗口默认 800×600 且无 `minWidth` | 小窗口下三栏挤到临界，体验差 |
| 首次体验 | 未打开文件时 `.document-content` 全空 | 新用户不知道能做什么、支持什么格式 |
| 工具条 | `.mark-toolbar` 只有一个颜色选择器；PDF 内部另有 `.pdf-toolbar`，两条并存 | 功能被稀释，视觉叠层 |
| 交互入口 | 高亮/批注**只有右键菜单**一条路径，菜单固定 200px，无图标无快捷键提示 | 发现性极差，用户大概率不知道能标注 |
| 状态栏 | 只显示「N 字符」 | 浪费了放字号、缩放、只读状态、进度条的位置 |
| 文件列表 | 图标只有 `T` / `M` / `‹›` 三种字符（`App.svelte` L489） | 类型区分弱，无 PDF/DOCX 专属图标 |
| 模板残留 | `src/app.html` 的 `<title>` 仍是 `Tauri + SvelteKit + Typescript App`；`lang="en"` | 不专业，发版前必须修 |
| 字体 | 声明 `Inter` 但未打包，Windows 实际回退 Segoe UI；中英文混排 | 排版不可控 |
| 可维护性 | 样式全部压在 `App.svelte` 单行 2000+ 字符里（L616–L618） | 改动风险高，建议拆文件 |

---

## 2. 优化清单（按优先级）

| 优先级 | 优化项 | 落地要点 | 估算 |
|---|---|---|---|
| **P0** | 设计 token + 暗色模式 | 字号/圆角/间距/颜色收进 `:root` 变量；补 `[data-theme="dark"]` | 半天 |
| **P0** | 选区悬浮工具条 | 划词后选区上方浮出：4 个高亮色点 + 批注 + 复制；右键菜单保留兜底 | 半天 |
| **P0** | 欢迎页 / 空状态 | 无文件时展示：不拖入提示 + 打开文件/文件夹大按钮 + 支持格式徽章 + 最近 5 条 | 2 小时 |
| **P1** | 侧栏折叠 + 窗口最小尺寸 | 左右栏加收起按钮，列宽走 CSS 变量；`tauri.conf.json` 补 `minWidth: 960, minHeight: 620` | 2 小时 |
| **P1** | 合并工具条 | 统一一条：文件名 + 类型徽章 + 颜色 + 缩放 + 框选 + 只读标识 | 2 小时 |
| **P1** | 键盘快捷键 | `Ctrl+O` 打开、`Ctrl+B` 折叠批注栏、`Ctrl+1..4` 切高亮色、`F2` 编辑选中批注、`Esc` 关闭弹层（已有） | 2 小时 |
| **P1** | 字号整体上调 | 正文 13–14px，面板标题 12px，次要信息下限 11px，统一 `line-height` | 1 小时 |
| **P2** | Markdown 目录 / 阅读进度 | 右侧加 Tab「批注 / 大纲」，滚动高亮当前标题；状态栏显示阅读进度百分比 | 半天 |
| **P2** | 批注面板增强 | 按颜色/类型筛选、搜索、PDF 按页分组；SVG 连线只在 hover/选中时显示，平时隐藏降噪 | 半天 |
| **P2** | 文件类型图标 | 内联 SVG + 类型色标替换 `T/M/‹›` 字符 | 1 小时 |
| **P3** | 细节打磨 | 修 `app.html` 标题/`lang="zh-CN"`；圆角/阴影统一 3 档；`focus-visible` 焦点环；切换文件 150ms 淡入 | 2 小时 |

---

## 3. 关键改造示例

### 3.1 设计 token（替换散落的硬编码）

建议新建 `src/styles/tokens.css`，在 `App.svelte` 顶层 import：

```css
:root {
  /* 文字 */
  --text: #1f2430;
  --text-2: #5b6474;
  --muted: #8b93a3;
  /* 表面 */
  --bg: #f5f6f8;
  --panel: #fbfbfc;
  --surface: #ffffff;
  --line: #e6e8ee;
  --line-strong: #d5d9e2;
  /* 主色与高亮色 */
  --accent: #4c72e8;
  --accent-soft: #edf1ff;
  --hl-red: #ffb3b3;
  --hl-yellow: #ffe58f;
  --hl-green: #b7eb8f;
  --hl-blue: #b3d4ff;
  /* 形状 */
  --radius-sm: 6px;
  --radius-md: 10px;
  --radius-lg: 14px;
  --shadow-sm: 0 1px 2px #1018280d;
  --shadow-md: 0 6px 24px #1018281f;
  /* 字号 */
  --fs-xs: 11px;
  --fs-sm: 12px;
  --fs-md: 13px;
  --fs-lg: 15px;
}

[data-theme="dark"] {
  --text: #e6e9f0;
  --text-2: #a9b1c1;
  --muted: #7a8394;
  --bg: #14161b;
  --panel: #191c22;
  --surface: #1f232b;
  --line: #2a2f3a;
  --line-strong: #3a4150;
  --accent: #6d8ef5;
  --accent-soft: #232b45;
  --shadow-md: 0 6px 24px #00000066;
}
```

替换完 `background: white` → `var(--surface)`、`#edf1ff` → `var(--accent-soft)` 后，暗色模式一次性生效。
主题切换用一个 `data-theme` 绑定到 `document.documentElement`，状态持久化到 `localStorage`，键名建议 `lightmark.theme`。

### 3.2 选区悬浮工具条（把高亮入口从右键菜单解放出来）

```svelte
{#if floatingBar}
  <div class="float-bar" style={`left:${floatingBar.x}px;top:${floatingBar.y}px`}>
    {#each HL_COLORS as c}
      <button
        class="dot"
        style={`--c:${c}`}
        aria-label="高亮"
        onclick={() => quickHighlight(c)}
      ></button>
    {/each}
    <span class="sep"></span>
    <button onclick={() => openNoteFromBar()}>✎ 批注</button>
  </div>
{/if}
```

```css
.float-bar {
  position: fixed;
  z-index: 60;
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 6px 8px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface);
  box-shadow: var(--shadow-md);
}
.dot {
  width: 18px;
  height: 18px;
  border: 2px solid var(--surface);
  border-radius: 50%;
  background: var(--c);
  box-shadow: 0 0 0 1px var(--line);
  cursor: pointer;
}
```

触发逻辑：在现有 `openSelectionMenu` 附近监听 `mouseup` / `selectionchange`，取 `Range.getBoundingClientRect()`，满足 `!range.collapsed` 且选区在 `.document-content` 内时显示；滚动或失焦时隐藏。

### 3.3 空状态欢迎页（放在 `.document-content` 最前面的分支）

```svelte
{:else if !selectedPath}
  <div class="welcome">
    <div class="welcome-mark">L</div>
    <h1>LightMark</h1>
    <p>只读打开本地文档，高亮与批注存在原文件旁，不改原文。</p>
    <div class="welcome-actions">
      <button class="primary" onclick={chooseFile}>打开文件</button>
      <button class="secondary" onclick={chooseFolder}>打开文件夹</button>
    </div>
    <div class="format-badges">
      {#each ["TXT", "MD", "代码", "PDF", "DOCX", "DOC"] as f}
        <span>{f}</span>
      {/each}
    </div>
    <p class="hint">也可以把文件拖进窗口</p>
  </div>
{:else if message}
  …
```

```css
.welcome {
  height: 100%;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 14px;
  padding: 40px;
  text-align: center;
}
.welcome h1 {
  margin: 0;
  font-size: 22px;
  letter-spacing: -0.3px;
}
.welcome-actions {
  display: flex;
  gap: 10px;
  margin-top: 6px;
}
.welcome-actions button {
  padding: 9px 20px;
  border-radius: var(--radius-sm);
  font-size: var(--fs-md);
}
.format-badges {
  display: flex;
  gap: 6px;
  margin-top: 10px;
}
.format-badges span {
  padding: 3px 9px;
  border: 1px solid var(--line);
  border-radius: 999px;
  color: var(--muted);
  font-size: var(--fs-xs);
}
```

### 3.4 窗口尺寸配置（`src-tauri/tauri.conf.json`）

```json
{
  "title": "LightMark",
  "width": 1100,
  "height": 720,
  "minWidth": 960,
  "minHeight": 620
}
```

同时把 `app.html` 的 `<html lang="zh-CN">`、`<title>` 改成 `LightMark`。

---

## 4. 不建议做的

- **不引入组件库 / 图标库**：会破坏 10MB 体积目标，内联 SVG + 手写 CSS 足够。
- **不堆动效**：只保留切换淡入与工具条 120ms 出现，其余克制。
- **不把样式继续留在 `App.svelte` 单行里**：拆分 `src/styles/tokens.css` + `base.css`，降低后续改造成本。

---

## 5. 建议执行顺序

1. **第一批（P0）**：token 体系 + 暗色模式 → 悬浮工具条 → 欢迎页。三项互不耦合，视觉提升最明显。
2. **第二批（P1）**：侧栏折叠 + 窗口最小尺寸 → 合并工具条 → 快捷键 → 字号上调。
3. **第三批（P2/P3）**：目录大纲、批注增强、图标、细节打磨。

每批完成跑一次 `npm run check` 与 `npm test`，确认标记锚点与 sidecar 测试不回退。
