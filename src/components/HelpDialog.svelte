<script lang="ts">
  import type { Language } from "../lib/i18n";

  let { open, language, onClose, onReplayWelcome }: {
    open: boolean;
    language: Language;
    onClose: () => void;
    onReplayWelcome: () => void;
  } = $props();

  let dialog = $state<HTMLDialogElement | null>(null);

  $effect(() => {
    if (open && dialog && !dialog.open) dialog.showModal();
    if (!open && dialog?.open) dialog.close();
  });

  const chineseShortcuts = [
    ["Ctrl+O", "打开文件"],
    ["Ctrl+B", "折叠或展开右侧批注栏"],
    ["Ctrl+1 至 Ctrl+4", "切换预设高亮颜色"],
    ["Ctrl+F", "在 DOCX 中查找关键词"],
    ["Enter / Shift+Enter", "移动到下一个 / 上一个搜索结果"],
    ["F2", "编辑当前选中的批注"],
    ["Esc", "关闭搜索或菜单，取消弹层"],
  ];
  const englishShortcuts = [
    ["Ctrl+O", "Open a file"],
    ["Ctrl+B", "Collapse or expand the annotation panel"],
    ["Ctrl+1 to Ctrl+4", "Choose a preset highlight color"],
    ["Ctrl+F", "Find a keyword in DOCX"],
    ["Enter / Shift+Enter", "Move to the next / previous search result"],
    ["F2", "Edit the selected note"],
    ["Esc", "Close search or menus, cancel a dialog"],
  ];
</script>

<dialog class="help-dialog" bind:this={dialog} onclose={onClose}>
  <header class="help-header">
    <div class="help-title-wrap">
      <span class="help-symbol" aria-hidden="true">?</span>
      <div>
        <h2>{language === "zh" ? "LightMark 使用帮助" : "LightMark Help"}</h2>
        <p>{language === "zh" ? "阅读、标注与分享本地文档" : "Read, annotate, and share local documents"}</p>
      </div>
    </div>
    <button class="help-close" aria-label={language === "zh" ? "关闭帮助" : "Close help"} onclick={() => dialog?.close()}>×</button>
  </header>

  <div class="help-content">
    {#if language === "zh"}
      <section>
        <h3>快速开始</h3>
        <ol>
          <li>选择“打开文件”读取单个文档，选择“打开文件夹”浏览目录，或从资源管理器拖入支持的文件和文件夹。</li>
          <li>选择正文文字后右键，可添加高亮或批注。扫描版 PDF 可右键选择“框选标注”，再拖动页面区域。</li>
          <li>点击右侧标注可跳回原文。完成后可导出分享包，或关闭窗口结束审阅。</li>
        </ol>
      </section>

      <section>
        <h3>支持的文件</h3>
        <p>支持 TXT、Markdown（MD/Markdown）、常见代码文件、PDF、DOCX 和 DOC。DOC 预览需要安装 LibreOffice。文件夹浏览只列出当前目录，不递归扫描子目录。</p>
      </section>

      <section>
        <h3>标注和导航</h3>
        <ul>
          <li>文字、Markdown、代码、DOCX 和有文字层的 PDF 支持选择文字后添加高亮或批注。</li>
          <li>扫描件或难以划词的 PDF 可使用页面框选。标注会记录页码和位置。</li>
          <li>DOCX 和 Markdown 可查看标题大纲。DOCX 支持关键词查找和结果跳转。</li>
          <li>标注可搜索、筛选、修改、删除，并可点击跳回对应内容。</li>
          <li>左侧“最近打开”可逐项选择、全选或批量移除历史记录，不会删除原文件。</li>
        </ul>
      </section>

      <section>
        <h3>保存与分享</h3>
        <p>原文件以只读方式打开。高亮和批注保存在同目录的 <code>&lt;原文件名&gt;.marks.json</code> 文件中。导出分享包会将原件与标注打包为 ZIP，导入时会验证内容并解压到独立目录。</p>
      </section>

      <section>
        <h3>快捷键</h3>
        <dl>{#each chineseShortcuts as [shortcut, description] (shortcut)}<div><dt><kbd>{shortcut}</kbd></dt><dd>{description}</dd></div>{/each}</dl>
      </section>

      <section>
        <h3>使用提示</h3>
        <ul>
          <li>扫描 PDF 没有文字层时无法搜索或划词，可使用框选标注。</li>
          <li>DOCX 复杂分页、文本框和浮动对象的预览效果可能与 Word 不同。</li>
          <li>TXT、Markdown 和代码文件按 UTF-8 读取。加密、损坏或特殊结构的 PDF 可能无法打开。</li>
        </ul>
      </section>
    {:else}
      <section>
        <h3>Get started</h3>
        <ol>
          <li>Choose “Open file” to read one document, choose “Open folder” to browse a folder, or drag supported files and folders from Explorer.</li>
          <li>Select text and right-click to add a highlight or note. For scanned PDFs, choose “Select area” from the context menu and drag over the page.</li>
          <li>Click an annotation to return to its source. Export a share package when your review is ready, or close the window to finish.</li>
        </ol>
      </section>

      <section>
        <h3>Supported files</h3>
        <p>LightMark supports TXT, Markdown, common code files, PDF, DOCX, and DOC. DOC preview requires LibreOffice. Folder browsing lists files in the selected folder and does not scan subfolders.</p>
      </section>

      <section>
        <h3>Annotations and navigation</h3>
        <ul>
          <li>Select text in text, Markdown, code, DOCX, or text-based PDFs to add a highlight or note.</li>
          <li>Use area selection for scans or PDF content that is difficult to select. Marks store the page and region.</li>
          <li>DOCX and Markdown provide heading outlines. DOCX also supports keyword search and result navigation.</li>
          <li>Search, filter, edit, and delete annotations, or click one to jump back to its source.</li>
          <li>Recent files can be selected individually, selected all at once, or removed from history without deleting source files.</li>
        </ul>
      </section>

      <section>
        <h3>Saving and sharing</h3>
        <p>Source files are opened read-only. Highlights and notes are stored in a neighboring <code>&lt;filename&gt;.marks.json</code> file. Export packages the source and annotations into a ZIP. Import validates the contents and extracts them to a separate folder.</p>
      </section>

      <section>
        <h3>Keyboard shortcuts</h3>
        <dl>{#each englishShortcuts as [shortcut, description] (shortcut)}<div><dt><kbd>{shortcut}</kbd></dt><dd>{description}</dd></div>{/each}</dl>
      </section>

      <section>
        <h3>Notes</h3>
        <ul>
          <li>Scanned PDFs without a text layer cannot be searched or text-selected. Use area selection instead.</li>
          <li>Complex pagination, text boxes, and floating objects in DOCX may look different from Microsoft Word.</li>
          <li>TXT, Markdown, and code files are read as UTF-8. Encrypted, damaged, or unusual PDFs may fail to open.</li>
        </ul>
      </section>
    {/if}
  </div>

  <footer class="help-footer">
    <button class="help-replay" onclick={onReplayWelcome}>{language === "zh" ? "重新显示首次欢迎页" : "Show the welcome screen again"}</button>
    <button class="primary" onclick={() => dialog?.close()}>{language === "zh" ? "完成" : "Done"}</button>
  </footer>
</dialog>

<style>
  .help-dialog {
    width: min(760px, calc(100% - 36px));
    max-width: 760px;
    max-height: min(84vh, 820px);
    padding: 0;
    overflow: hidden;
    border: 1px solid var(--line);
    border-radius: var(--radius-lg);
    background: var(--surface-raised);
    color: var(--text);
    box-shadow: var(--shadow-md);
  }

  .help-dialog::backdrop { background: #10182878; backdrop-filter: blur(2px); }
  .help-header, .help-title-wrap, .help-footer { display: flex; align-items: center; }
  .help-header { justify-content: space-between; padding: 18px 22px; border-bottom: 1px solid var(--line); }
  .help-title-wrap { gap: 12px; }
  .help-symbol { display: grid; width: 36px; height: 36px; place-items: center; border-radius: 10px; background: var(--accent-soft); color: var(--accent); font-weight: 700; }
  .help-header h2 { margin: 0; font-size: 17px; }
  .help-header p { margin: 3px 0 0; color: var(--muted); font-size: var(--fs-xs); }
  .help-close { width: 32px; height: 32px; border: 0; border-radius: 7px; background: transparent; color: var(--muted); font-size: 22px; }
  .help-close:hover { background: var(--panel); color: var(--text); }
  .help-content { max-height: calc(min(84vh, 820px) - 132px); padding: 4px 24px 22px; overflow: auto; }
  .help-content section { padding: 14px 0 12px; border-bottom: 1px solid var(--line); }
  .help-content section:last-child { border-bottom: 0; }
  .help-content h3 { margin: 0 0 8px; color: var(--text); font-size: 13px; }
  .help-content p, .help-content li { color: var(--text-secondary); font-size: var(--fs-sm); line-height: 1.65; }
  .help-content p { margin: 0; }
  .help-content ol, .help-content ul { margin: 0; padding-left: 20px; }
  .help-content li + li { margin-top: 3px; }
  .help-content code { padding: 2px 4px; border-radius: 4px; background: var(--panel); color: var(--text); }
  .help-content dl { margin: 0; }
  .help-content dl > div { display: grid; grid-template-columns: 170px 1fr; gap: 12px; padding: 5px 0; }
  .help-content dt, .help-content dd { margin: 0; font-size: var(--fs-sm); }
  .help-content dd { color: var(--text-secondary); line-height: 1.5; }
  .help-content kbd { font-size: 10px; }
  .help-footer { justify-content: space-between; gap: 10px; padding: 12px 22px; border-top: 1px solid var(--line); }
  .help-footer button { min-height: 34px; padding: 7px 12px; border: 1px solid var(--line-strong); border-radius: var(--radius-sm); background: var(--surface); color: var(--text-secondary); font-size: var(--fs-sm); }
  .help-footer .primary { border-color: var(--accent); background: var(--accent); color: #fff; }
  @media (max-width: 620px) { .help-content dl > div { grid-template-columns: 1fr; gap: 3px; } }
</style>
