<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { open } from "@tauri-apps/plugin-dialog";
  import { fileName, getFileType } from "./lib/fileTypes";
  import type { ViewerKind } from "./lib/fileTypes";
  import TextViewer from "./viewers/TextViewer.svelte";
  import CodeViewer from "./viewers/CodeViewer.svelte";
  import MarkdownViewer from "./viewers/MarkdownViewer.svelte";
  import PdfViewer from "./viewers/PdfViewer.svelte";
  import DocxViewer from "./viewers/DocxViewer.svelte";
  import { createDocxAnchor, resolveDocxAnchor } from "./marks/docxAnchor";
  import { createTextAnchor, decorateTextRanges, markdownQuoteRange, markdownSelectionOffsets, resolveTextAnchor, selectedQuote, selectionOffsets, type ResolvedAnchor } from "./marks/anchor";
  import { createMark, emptySidecar, readSidecar, updateNoteMark, writeSidecar, visibleNotes } from "./marks/store";
  import type { Mark, MarkFormat, Sidecar } from "./marks/types";
  import type { PdfAnchor } from "./marks/types";
import { updatePdfFileOrphans } from "./marks/pdfAnchor";
  import { addRecentFile, parseRecentFiles, RECENT_FILES_KEY } from "./lib/recentFiles";

  type FileEntry = { path: string; name: string };
  let files = $state<FileEntry[]>([]);
  let recentFiles = $state<string[]>([]);
  let selectedPath = $state("");
  let content = $state("");
  let docxBytes = $state<ArrayBuffer | null>(null);
  let docxText = $state("");
  let pdfFileSize = $state(0);
  let pdfFileUnchanged = $state(true);
  let pdfJumpRequest = $state<{ page: number; token: number } | null>(null);
  let pdfSelection: { anchor: PdfAnchor; quote: string } | null = null;
  let viewer = $state<ViewerKind>("unsupported");
  let message = $state("");
  let busy = $state(false);
  let viewerRoot = $state<HTMLDivElement | null>(null);
  let marks = $state<Mark[]>([]);
  let sidecar = $state<Sidecar | null>(null);
  let activeColor = $state("#ffe58f");
  let markError = $state("");
  let decorationRun = 0;
  let viewerRenderVersion = $state(0);
  type TextSelectionSnapshot = { kind: "text"; start: number; end: number; quote: string; path: string; source: string };
  type DocxSelectionSnapshot = { kind: "docx"; start: number; end: number; quote: string; path: string; source: string };
  type PdfSelectionSnapshot = { kind: "pdf"; anchor: PdfAnchor; quote: string; path: string; source: string };
  type SelectionSnapshot = TextSelectionSnapshot | DocxSelectionSnapshot | PdfSelectionSnapshot;
  let contextMenu = $state<{ x: number; y: number; selection: SelectionSnapshot | null; highlightIds: string[]; unmappedQuote: string } | null>(null);
  let noteDraft = $state<{ selection: SelectionSnapshot; text: string; markId?: string } | null>(null);
  let activeNoteId = $state<string | null>(null);
  let saving = $state(false);
  let navigationRun = 0;
  let workspaceRoot: HTMLDivElement;
  let marksListRoot: HTMLDivElement;
  let connectorPaths = $state<{ id: string; path: string; color: string }[]>([]);
  const notes = $derived(visibleNotes(marks));

  onMount(() => {
    try { recentFiles = parseRecentFiles(localStorage.getItem(RECENT_FILES_KEY)); }
    catch { recentFiles = []; }
    const observer = new ResizeObserver(updateConnectors);
    if (workspaceRoot) observer.observe(workspaceRoot);
    if (viewerRoot) observer.observe(viewerRoot);
    if (marksListRoot) observer.observe(marksListRoot);
    window.addEventListener("resize", updateConnectors);
    return () => {
      observer.disconnect();
      window.removeEventListener("resize", updateConnectors);
    };
  });

  const extension = $derived(selectedPath.split(".").pop()?.toLowerCase() ?? "");
  const currentName = $derived(selectedPath ? fileName(selectedPath) : "尚未打开文件");
  const displayedTextLength = $derived(viewer === "docx" ? docxText.length : content.length);

  async function chooseFile() {
    const selected = await open({ multiple: false, directory: false });
    if (typeof selected === "string") await loadFile(selected);
  }

  async function chooseFolder() {
    const selected = await open({ multiple: false, directory: true });
    if (typeof selected !== "string") return;
    busy = true;
    try {
      files = await invoke<FileEntry[]>("list_supported_files", { path: selected });
      if (files.length) await loadFile(files[0].path);
      else message = "此文件夹中没有支持的文件。";
    } catch (error) {
      message = `读取文件夹失败：${String(error)}`;
    } finally { busy = false; }
  }

  async function loadFile(path: string) {
    contextMenu = null;
    noteDraft = null;
    activeNoteId = null;
    pdfSelection = null;
    docxBytes = null;
    docxText = "";
    selectedPath = path;
    viewer = getFileType(path);
    if (viewer === "unsupported") {
      content = "";
      pdfFileSize = 0;
      marks = [];
      sidecar = null;
      message = `暂不支持 ${fileName(path)}。`;
      return;
    }
    busy = true;
    message = "";
    markError = "";
    try {
      let currentPdfInfo: { fileSize: number; mtime: number } | null = null;
      if (viewer === "pdf") {
        currentPdfInfo = await invoke<{ fileSize: number; mtime: number }>("get_file_info", { path });
        pdfFileSize = currentPdfInfo.fileSize;
        content = "";
      } else if (viewer === "docx" || viewer === "doc") {
        const bytes = viewer === "doc"
          ? await invoke<number[]>("convert_doc_to_docx_optional", { path })
          : await invoke<number[]>("read_file_bytes", { path });
        docxBytes = Uint8Array.from(bytes).buffer;
        content = "";
        pdfFileSize = 0;
        viewer = "docx";
      } else {
        pdfFileSize = 0;
        content = await invoke<string>("read_text_file", { path });
      }
      if (!files.some((file) => file.path === path)) files = [{ path, name: fileName(path) }, ...files];
      recentFiles = addRecentFile(recentFiles, path);
      try { localStorage.setItem(RECENT_FILES_KEY, JSON.stringify(recentFiles)); }
      catch { /* Recent history is optional when local storage is unavailable. */ }
      try {
        const storedSidecar = await readSidecar(path);
        sidecar = storedSidecar ?? emptySidecar(path);
        if (viewer === "pdf" && currentPdfInfo) {
          const hasPdfMarks = storedSidecar?.marks.some((mark) => mark.format === "pdf") ?? false;
          pdfFileUnchanged = !hasPdfMarks || (sidecar.fileSize === currentPdfInfo.fileSize && sidecar.mtime === currentPdfInfo.mtime);
          marks = updatePdfFileOrphans(sidecar.marks, pdfFileUnchanged);
          sidecar = { ...sidecar, marks };
          if (!pdfFileUnchanged) markError = "PDF 文件已更改，现有标记已标为孤立";
        } else {
          pdfFileUnchanged = true;
          marks = sidecar.marks;
          if (viewer !== "docx") await validateMarks(content, marks);
        }
      } catch (error) {
        sidecar = emptySidecar(path);
        marks = [];
        markError = `无法读取标记文件：${String(error)}`;
      }
    } catch (error) {
      content = "";
      marks = [];
      sidecar = null;
      message = getFileType(path) === "doc" ? String(error) : `无法读取文件：${String(error)}`;
    } finally { busy = false; }
  }

  async function validateMarks(source: string, items: Mark[]) {
    const checked = await Promise.all(items.filter((mark) => mark.format !== "pdf" && mark.format !== "docx").map(async (mark) => ({
      ...mark,
      orphan: (await resolveTextAnchor(source, mark.anchor as import("./marks/types").TextAnchor)).orphan,
    })));
    marks = [...checked, ...items.filter((mark) => mark.format === "docx")];
  }

  async function onDocxRendered(source: string) {
    docxText = source;
    viewerRenderVersion++;
    const checked = await Promise.all(marks.map(async (mark) => mark.format === "docx"
      ? { ...mark, orphan: resolveDocxAnchor(source, mark.anchor as import("./marks/types").DocxAnchor).orphan }
      : mark));
    marks = checked;
  }

  $effect(() => {
    const root = viewerRoot;
    const currentMarks = marks;
    const currentViewer = viewer;
    const source = currentViewer === "docx" ? docxText : content;
    const selectedNote = activeNoteId;
    const renderVersion = viewerRenderVersion;
    void renderVersion;
    if (!root || currentViewer === "pdf") return;
    const run = ++decorationRun;
    void (async () => {
      const ranges = new Map<string, ResolvedAnchor>();
      for (const mark of currentMarks) {
        if (mark.format === "pdf") continue;
        let checked: ResolvedAnchor;
        if (currentViewer === "docx") {
          if (mark.format !== "docx") continue;
          checked = resolveDocxAnchor(source, mark.anchor as import("./marks/types").DocxAnchor);
        } else {
          if (mark.format === "docx" || !("start" in mark.anchor)) continue;
          checked = await resolveTextAnchor(source, mark.anchor);
        }
        if (checked.orphan) continue;
        if (currentViewer === "markdown") {
          const domRange = markdownQuoteRange(root, mark.anchor.textQuote);
          if (!domRange) continue;
          ranges.set(mark.id, { ...domRange, orphan: false });
        } else ranges.set(mark.id, checked);
      }
      if (run !== decorationRun) return;
      decorateTextRanges(root, currentMarks, ranges, selectedNote);
      requestAnimationFrame(updateConnectors);
      if (selectedNote) root.querySelector<HTMLElement>(`[data-lightmark-id="${CSS.escape(selectedNote)}"]`)?.scrollIntoView({ behavior: "smooth", block: "center" });
      const nextMarks = currentMarks.map((mark) => ({ ...mark, orphan: !ranges.has(mark.id) }));
      if (nextMarks.some((mark, index) => mark.orphan !== currentMarks[index]?.orphan)) marks = nextMarks;
    })();
  });

  function selectedRange() {
    if (!viewerRoot || (viewer === "docx" ? !docxText : !content)) return null;
    const root = viewer === "docx" ? viewerRoot.querySelector<HTMLElement>(".docx-content") : viewerRoot;
    if (!root) return null;
    if (viewer === "docx") return selectionOffsets(root, docxText);
    return viewer === "markdown" ? markdownSelectionOffsets(root, content) : selectionOffsets(root, content);
  }

  function pdfSelectionChanged(selection: { anchor: PdfAnchor; quote: string } | null, quote: string) {
    pdfSelection = selection;
    if (quote) markError = "";
  }

  function pdfAnchorValidation(id: string, valid: boolean) {
    const current = marks.find((mark) => mark.id === id);
    if (!current || current.orphan) return;
    const updated = marks.map((mark) => mark.id === id ? { ...mark, orphan: !valid } : mark);
    marks = updated;
    if (sidecar) sidecar = { ...sidecar, marks: updated };
  }

  function openSelectionMenu(event: MouseEvent) {
    // The document surface always owns its context menu, even for unmappable selections.
    event.preventDefault();
    contextMenu = null;
    if (busy || saving || message || !sidecar) return;
    const selected = viewer === "pdf" && pdfSelection
      ? pdfSelection
      : selectedRange();
    const quote = viewerRoot ? selectedQuote(viewerRoot) : "";
    const target = event.target instanceof Element ? event.target.closest<HTMLElement>("[data-lightmark-id]") : null;
    const highlightIds = marks.filter((mark) => mark.type === "highlight" && mark.id === target?.dataset.lightmarkId).map((mark) => mark.id);
    if (!selected && !highlightIds.length && !quote) {
      markError = "";
      return;
    }
    contextMenu = {
      x: Math.max(8, Math.min(event.clientX, window.innerWidth - 210)),
      y: Math.max(8, Math.min(event.clientY, window.innerHeight - 190)),
      selection: selected ? ("anchor" in selected
        ? { kind: "pdf", ...selected, path: selectedPath, source: selectedPath + ":" + pdfFileSize }
        : viewer === "docx"
          ? { kind: "docx", ...selected, path: selectedPath, source: docxText }
          : { kind: "text", ...selected, path: selectedPath, source: content }) : null,
      highlightIds,
      unmappedQuote: !selected ? quote : "",
    };
    markError = "";
  }

  function updateConnectors() {
    if (!workspaceRoot || !viewerRoot || !marksListRoot) {
      connectorPaths = [];
      return;
    }
    const workspace = workspaceRoot.getBoundingClientRect();
    const viewer = viewerRoot.getBoundingClientRect();
    const notesPane = marksListRoot.getBoundingClientRect();
    const paths: typeof connectorPaths = [];
    for (const note of notes) {
      if (note.orphan) continue;
      const anchor = viewerRoot.querySelector<HTMLElement>(`[data-lightmark-id="${CSS.escape(note.id)}"]`);
      const card = marksListRoot.querySelector<HTMLElement>(`[data-note-id="${CSS.escape(note.id)}"]`);
      if (!anchor || !card) continue;
      const rects = Array.from(anchor.getClientRects());
      const source = rects.at(-1);
      const target = card.getBoundingClientRect();
      if (!source || source.bottom < viewer.top || source.top > viewer.bottom || target.bottom < notesPane.top || target.top > notesPane.bottom) continue;
      const startX = source.right - workspace.left + 2;
      const startY = source.top + source.height / 2 - workspace.top;
      const endX = target.left - workspace.left - 5;
      const endY = target.top + Math.min(target.height / 2, 32) - workspace.top;
      const bendX = Math.max(startX + 8, endX - 20);
      paths.push({
        id: note.id,
        color: note.color,
        path: `M ${startX} ${startY} L ${bendX} ${startY} L ${endX} ${endY}`,
      });
    }
    connectorPaths = paths;
  }

  function useMenuAction(type: Mark["type"]) {
    const snapshot = contextMenu?.selection;
    contextMenu = null;
    if (!snapshot) return;
    if (type === "note") noteDraft = { selection: snapshot, text: "" };
    else void addMark(type, snapshot);
  }

  async function addMark(type: Mark["type"], selected: SelectionSnapshot, note = "") {
    const sourceKey = selected.kind === "pdf" ? selectedPath + ":" + pdfFileSize : selected.kind === "docx" ? docxText : content;
    if (saving || !sidecar || selected.path !== selectedPath || selected.source !== sourceKey) return;
    saving = true;
    const format: MarkFormat = selected.kind === "pdf" ? "pdf" : selected.kind === "docx" ? "docx" : viewer === "text" ? "text" : viewer === "markdown" ? "markdown" : "code";
    try {
      const anchor = selected.kind === "pdf" ? selected.anchor : selected.kind === "docx"
        ? createDocxAnchor(docxText, selected.start, selected.end)
        : await createTextAnchor(content, selected.start, selected.end);
      const mark = createMark(format, type, anchor, note.trim(), type === "note" ? "#dc6666" : activeColor);
      sidecar = await writeSidecar(selectedPath, { ...sidecar, marks: [...sidecar.marks, mark] });
      marks = sidecar.marks;
      if (viewer === "pdf") pdfFileUnchanged = true;
      if (type === "note") activeNoteId = mark.id;
      noteDraft = null;
      markError = "";
      window.getSelection()?.removeAllRanges();
    } catch (error) { markError = `保存标记失败：${String(error)}`; }
    finally { saving = false; }
  }

  async function removeMark(id: string) {
    if (!selectedPath || !sidecar || saving) return;
    saving = true;
    try {
      sidecar = await writeSidecar(selectedPath, { ...sidecar, marks: sidecar.marks.filter((mark) => mark.id !== id) });
      marks = sidecar.marks;
      if (activeNoteId === id) activeNoteId = null;
      markError = "";
    } catch (error) { markError = `删除标记失败：${String(error)}`; }
    finally { saving = false; }
  }

  function editNote(mark: Mark, event: MouseEvent) {
    event.stopPropagation();
    if (saving || mark.type !== "note") return;
    activeNoteId = mark.id;
    const selection: SelectionSnapshot = mark.format === "pdf"
      ? { kind: "pdf", anchor: mark.anchor as PdfAnchor, quote: mark.anchor.textQuote, path: selectedPath, source: selectedPath + ":" + pdfFileSize }
      : mark.format === "docx"
        ? { kind: "docx", start: 0, end: mark.anchor.textQuote.length, quote: mark.anchor.textQuote, path: selectedPath, source: docxText }
        : { kind: "text", start: (mark.anchor as import("./marks/types").TextAnchor).start, end: (mark.anchor as import("./marks/types").TextAnchor).end, quote: mark.anchor.textQuote, path: selectedPath, source: content };
    noteDraft = { markId: mark.id, text: mark.note, selection };
  }

  async function saveNoteDraft() {
    if (!noteDraft) return;
    if (!noteDraft.markId) {
      await addMark("note", noteDraft.selection, noteDraft.text);
      return;
    }
    const expectedSource = noteDraft.selection.kind === "pdf" ? selectedPath + ":" + pdfFileSize : noteDraft.selection.kind === "docx" ? docxText : content;
    if (!sidecar || saving || noteDraft.selection.path !== selectedPath || noteDraft.selection.source !== expectedSource) return;
    saving = true;
    try {
      const mark = sidecar.marks.find((item) => item.id === noteDraft!.markId);
      if (!mark) throw new Error("批注已不存在");
      const updated = updateNoteMark(mark, noteDraft.text);
      sidecar = await writeSidecar(selectedPath, {
        ...sidecar,
        marks: sidecar.marks.map((item) => item.id === updated.id ? updated : item),
      });
      marks = sidecar.marks;
      noteDraft = null;
      markError = "";
    } catch (error) { markError = `更新批注失败：${String(error)}`; }
    finally { saving = false; }
  }

  async function closeFile(path: string, event?: MouseEvent) {
    event?.stopPropagation();
    if (saving) return;
    files = files.filter((file) => file.path !== path);
    if (path !== selectedPath) return;
    const nextPath = files[0]?.path;
    if (nextPath) {
      await loadFile(nextPath);
      return;
    }
    selectedPath = "";
    content = "";
    docxBytes = null;
    docxText = "";
    pdfFileSize = 0;
    viewer = "unsupported";
    marks = [];
    sidecar = null;
    activeNoteId = null;
    markError = "";
    message = "";
  }

  async function jumpToMark(mark: Mark) {
    if (mark.orphan || !viewerRoot) return;
    if ("page" in mark.anchor) {
      activeNoteId = mark.id;
      pdfJumpRequest = { page: mark.anchor.page, token: (pdfJumpRequest?.token ?? 0) + 1 };
      return;
    }
    const run = ++navigationRun;
    const source = mark.format === "docx" ? docxText : content;
    if (mark.format === "docx") {
      const checked = resolveDocxAnchor(source, mark.anchor as import("./marks/types").DocxAnchor);
      if (checked.orphan) {
        marks = marks.map((item) => item.id === mark.id ? { ...item, orphan: true } : item);
        markError = "此批注关联的原文已失效。";
        return;
      }
      activeNoteId = mark.id;
      requestAnimationFrame(updateConnectors);
      return;
    }
    if (!("start" in mark.anchor)) return;
    const checked = await resolveTextAnchor(source, mark.anchor);
    if (run !== navigationRun || source !== content) return;
    const range = viewer === "markdown" ? markdownQuoteRange(viewerRoot, mark.anchor.textQuote) : checked;
    if (checked.orphan || !range) {
      marks = marks.map((item) => item.id === mark.id ? { ...item, orphan: true } : item);
      markError = "此批注关联的原文已失效。";
      return;
    }
    activeNoteId = mark.id;
    viewerRoot.querySelector<HTMLElement>(`[data-lightmark-id="${CSS.escape(mark.id)}"]`)?.scrollIntoView({ behavior: "smooth", block: "center" });
  }

  function dismissMenus(event: PointerEvent) {
    if (!(event.target instanceof Element) || !event.target.closest(".selection-menu")) contextMenu = null;
  }

  function handleKey(event: KeyboardEvent) {
    if (event.key === "Escape") {
      contextMenu = null;
      if (!saving) noteDraft = null;
    }
  }

  function suppressNativeContextMenu(event: MouseEvent) {
    event.preventDefault();
  }

  function openNoteDialog(dialog: HTMLDialogElement) {
    dialog.showModal();
    dialog.querySelector<HTMLTextAreaElement>("textarea")?.focus();
  }
</script>

<svelte:head><title>LightMark</title><meta name="description" content="轻量本地文档查看器" /></svelte:head>
<svelte:window onpointerdown={dismissMenus} onkeydown={handleKey} onblur={() => contextMenu = null} oncontextmenu={suppressNativeContextMenu} />

<div class="app-shell">
  <header class="topbar">
    <div class="brand"><span class="brand-mark">L</span><span>LightMark</span></div>
  </header>

  <div class="workspace" bind:this={workspaceRoot}>
    <svg class="comment-connectors" aria-hidden="true">
      {#each connectorPaths as connector (connector.id)}
        <path d={connector.path} stroke={connector.color} />
      {/each}
    </svg>
    <aside class="sidebar left">
      <div class="section-title"><span>打开的文件</span><span class="count">{files.length}</span></div>
      <div class="open-actions">
        <button class="secondary" onclick={chooseFolder} disabled={busy || saving}>打开文件夹</button>
        <button class="primary" onclick={chooseFile} disabled={busy || saving}>＋ 文件</button>
      </div>
      {#if files.length}
        <nav class="file-list" aria-label="文件列表">
          {#each files as file (file.path)}
            <div class="file-row-wrap" class:active={file.path === selectedPath}>
            <button class="file-row" onclick={() => loadFile(file.path)} disabled={busy || saving} title={file.path}>
              <span class="file-icon">{getFileType(file.path) === "code" ? "‹›" : getFileType(file.path) === "markdown" ? "M" : "T"}</span>
              <span class="file-name">{file.name}</span>
            </button>
            <button class="close-file" aria-label={`关闭 ${file.name}`} title="关闭文件" disabled={busy || saving} onclick={(event) => closeFile(file.path, event)}>×</button>
            </div>
          {/each}
        </nav>
      {/if}
      <div class="section-title recent-title"><span>最近打开</span><span class="count">{recentFiles.length}</span></div>
      {#if recentFiles.length}
        <nav class="recent-list" aria-label="最近打开的文件">
          {#each recentFiles as path (path)}
            <button class="recent-row" class:active={path === selectedPath} onclick={() => loadFile(path)} disabled={busy || saving} title={path}>
              <span class="recent-dot">↻</span><span class="file-name">{fileName(path)}</span>
            </button>
          {/each}
        </nav>
      {/if}
    </aside>

    <main class="viewer-panel">
      <div class="document-bar"><div><div class="doc-title">{selectedPath ? currentName : ""}</div><div class="doc-subtitle">{selectedPath}</div></div></div>
      {#if selectedPath && !message && viewer !== "unsupported"}
        <div class="mark-toolbar">
          <label title="标记颜色"><span>颜色</span><input type="color" bind:value={activeColor} /></label>
          {#if markError}<span class="toolbar-error">{markError}</span>{/if}
        </div>
      {/if}
      <div class="document-content" role="region" aria-label="文档内容" bind:this={viewerRoot} oncontextmenu={openSelectionMenu} onscroll={() => { contextMenu = null; updateConnectors(); }}>
        {#if busy}<div class="empty-state"><span class="spinner"></span><p>正在读取文件…</p></div>
        {:else if message}<div class="empty-state"><div class="empty-icon">{selectedPath ? "!" : "↗"}</div><p>{message}</p></div>
        {:else if viewer === "text"}<TextViewer {content} />
        {:else if viewer === "markdown"}<MarkdownViewer {content} onRendered={() => viewerRenderVersion++} />
        {:else if viewer === "code"}<CodeViewer {content} {extension} onRendered={() => viewerRenderVersion++} />
        {:else if viewer === "docx" && docxBytes}<DocxViewer data={docxBytes} onRendered={onDocxRendered} onViewerError={(error) => message = error} />
        {:else if viewer === "pdf" && viewerRoot}<PdfViewer path={selectedPath} fileSize={pdfFileSize} {marks} {activeNoteId} fileUnchanged={pdfFileUnchanged} jumpRequest={pdfJumpRequest} scrollRoot={viewerRoot} onSelection={pdfSelectionChanged} onAnchorValidation={pdfAnchorValidation} onViewerError={(error) => markError = error} />
        {/if}
      </div>
      <footer class="statusbar"><span>{displayedTextLength ? `${displayedTextLength.toLocaleString()} 字符` : ""}</span></footer>
    </main>

    <aside class="sidebar right">
      <div class="section-title">批注 <span class="count">{notes.length}</span></div>
      <div class="marks-list" bind:this={marksListRoot} onscroll={updateConnectors}>
        {#if markError}<div class="mark-error">{markError}</div>{/if}
        {#if notes.length}
          {#each notes as mark (mark.id)}
            <div class="mark-card" class:orphan={mark.orphan} class:active-note={activeNoteId === mark.id} data-note-id={mark.id}>
              <button class="mark-open" onclick={() => jumpToMark(mark)} disabled={mark.orphan}>
                <span class="mark-note">{mark.note}</span>
                {#if mark.orphan}<span class="orphan-label">原文已失效</span>{/if}
              </button>
              <div class="note-actions-inline">
                <button class="edit-mark" aria-label="修改批注" title="修改批注" disabled={saving} onclick={(event) => editNote(mark, event)}>✎</button>
                <button class="delete-mark" aria-label="删除批注" title="删除批注" disabled={saving} onclick={() => removeMark(mark.id)}>×</button>
              </div>
            </div>
          {/each}
        {:else}
          <div class="marks-empty"><div class="mark-symbol">✳</div><strong>还没有批注</strong></div>
        {/if}
      </div>
    </aside>
  </div>
</div>

{#if contextMenu}
  <div class="selection-menu" role="group" aria-label="选区操作" style={`left:${contextMenu.x}px;top:${contextMenu.y}px`}>
    <button disabled={saving || !contextMenu.selection} onclick={() => useMenuAction("highlight")}>高亮选中文字</button>
    <button disabled={saving || !contextMenu.selection} onclick={() => useMenuAction("note")}>添加批注</button>
    <label>颜色<input aria-label="高亮颜色" type="color" bind:value={activeColor} /></label>
    {#if contextMenu.unmappedQuote}<span class="menu-hint">选区无法唯一关联原文</span>{/if}
    {#if contextMenu.highlightIds.length}
      <button class="remove-highlight" disabled={saving} onclick={() => {
        const id = contextMenu?.highlightIds[0];
        contextMenu = null;
        if (id) void removeMark(id);
      }}>取消此处高亮</button>
    {/if}
  </div>
{/if}

{#if noteDraft}
    <dialog class="note-dialog" use:openNoteDialog aria-labelledby="note-dialog-title" oncancel={(event) => { event.preventDefault(); if (!saving) noteDraft = null; }}>
      <h2 id="note-dialog-title">{noteDraft.markId ? "修改批注" : "添加批注"}</h2>
      <p class="note-source">{noteDraft.selection.quote}</p>
      <label for="note-input">批注内容</label>
      <textarea id="note-input" rows="4" bind:value={noteDraft.text} placeholder="写下你的批注…" disabled={saving}></textarea>
      {#if markError}<p class="mark-error">{markError}</p>{/if}
      <div class="note-actions">
        <button disabled={saving} onclick={() => noteDraft = null}>取消</button>
        <button class="primary" disabled={saving || !noteDraft.text.trim()} onclick={saveNoteDraft}>{saving ? "保存中…" : "保存批注"}</button>
      </div>
    </dialog>
{/if}

<style>
  .comment-connectors { position: absolute; inset: 0; z-index: 4; width: 100%; height: 100%; overflow: visible; pointer-events: none; }
  .comment-connectors path { fill: none; stroke-width: 1.35; opacity: .88; vector-effect: non-scaling-stroke; }
  :global(mark[data-lightmark-type="note"]) { background: color-mix(in srgb, var(--mark-color) 23%, transparent); border-bottom: 2px solid var(--mark-color); border-radius: 1px; }
  :global(mark[data-lightmark-type="note"][data-active-note="true"]) { background: color-mix(in srgb, var(--mark-color) 42%, transparent); outline: 1px solid color-mix(in srgb, var(--mark-color) 72%, transparent); }
  :global(mark[data-lightmark-type="highlight"]) { border-radius: 2px; }
  .selection-menu { position: fixed; z-index: 50; width: 200px; padding: 5px; border: 1px solid var(--line); border-radius: 9px; background: white; box-shadow: 0 6px 24px #20242b22; }
  .selection-menu button, .selection-menu label { display: flex; align-items: center; justify-content: space-between; width: 100%; padding: 9px 10px; border: 0; border-radius: 5px; background: white; text-align: left; font-size: 12px; color: var(--text); }
  .selection-menu button:hover { background: #edf1ff; }
  .selection-menu input { width: 27px; height: 24px; border: 0; padding: 0; cursor: pointer; }
  .selection-menu .remove-highlight { color: #b85b53; border-top: 1px solid var(--line); }
  .selection-menu .menu-hint { display: block; padding: 7px 10px; color: #9a6570; font-size: 10px; line-height: 1.45; }
  .note-dialog::backdrop { background: #20242b33; }
  .note-dialog { width: min(440px, calc(100% - 40px)); padding: 24px; border: 0; border-radius: 12px; background: white; box-shadow: 0 12px 50px #20242b33; }
  .note-dialog h2 { margin: 0 0 15px; font-size: 16px; }
  .note-source { max-height: 72px; overflow: auto; padding-left: 10px; border-left: 3px solid #dce5ff; color: #9299a6; font-size: 12px; white-space: pre-wrap; overflow-wrap: anywhere; }
  .note-dialog label { display: block; margin: 15px 0 7px; color: #727a88; font-size: 12px; }
  .note-dialog textarea { box-sizing: border-box; width: 100%; padding: 10px; border: 1px solid #dfe3eb; border-radius: 7px; resize: vertical; font: inherit; font-size: 13px; }
  .note-actions { display: flex; justify-content: flex-end; gap: 8px; margin-top: 14px; }
  .note-actions button { padding: 7px 12px; border: 1px solid var(--line); border-radius: 6px; }
  .note-actions button:disabled { opacity: .5; cursor: default; }
  .mark-open .mark-note { color: var(--text); font-size: 12px; white-space: pre-wrap; }
  .orphan-label { font-size: 10px; color: #b57433; }
  :global(*) { box-sizing: border-box; }
  :global(html, body) { margin: 0; min-width: 760px; min-height: 100%; background: #f5f6f8; color: #20242b; font-family: Inter, "Segoe UI", "Microsoft YaHei", sans-serif; }
  :global(:root) { --text: #242832; --muted: #9299a6; --line: #e9ebef; --panel: #f6f7f9; --accent: #4c72e8; }
  .app-shell { height: 100vh; min-height: 520px; display: flex; flex-direction: column; }
  .topbar { height: 62px; flex: 0 0 62px; background: #fff; border-bottom: 1px solid var(--line); display: flex; align-items: center; justify-content: space-between; padding: 0 22px; }
  .brand { display: flex; align-items: center; gap: 11px; font-weight: 700; letter-spacing: -.2px; }.brand-mark { display: grid; place-items: center; width: 27px; height: 27px; border-radius: 8px; background: #4c72e8; color: white; font-size: 16px; }
  button { font: inherit; cursor: pointer; }.secondary { background: white; color: #505866; }.primary { background: #4c72e8; color: white; border-color: #4c72e8 !important; }
  .open-actions { display: flex; gap: 6px; padding: 0 9px 9px; }.open-actions button { min-width: 0; flex: 1; padding: 6px 5px; border: 1px solid var(--line); border-radius: 6px; font-size: 10px; white-space: nowrap; }.open-actions button:disabled { opacity: .55; cursor: wait; }
  .workspace { position: relative; flex: 1; min-height: 0; display: grid; grid-template-columns: 224px minmax(320px, 1fr) 250px; }.sidebar { position: relative; z-index: 1; background: #fbfbfc; display: flex; flex-direction: column; min-height: 0; }.left { border-right: 1px solid var(--line); }.right { border-left: 1px solid var(--line); }.section-title { height: 48px; flex: 0 0 48px; display: flex; align-items: center; justify-content: space-between; padding: 0 17px; color: #6f7683; font-size: 11px; font-weight: 700; letter-spacing: .5px; text-transform: uppercase; }.recent-title { border-top: 1px solid var(--line); }.count { padding: 2px 7px; border-radius: 10px; background: #f0f1f4; color: #89909d; font-size: 10px; }.file-list,.recent-list { overflow: auto; padding: 2px 8px; }.file-row-wrap { display: flex; align-items: center; margin: 2px 0; border-radius: 6px; }.file-row-wrap:hover { background: #f1f3f7; }.file-row-wrap.active { background: #edf1ff; color: #345bd0; }.file-row { flex: 1; min-width: 0; display: flex; align-items: center; gap: 9px; padding: 7px 6px 7px 9px; border: 0; border-radius: 6px; background: transparent; text-align: left; color: #5d6471; font-size: 12px; }.file-row:hover { background: transparent; }.close-file { width: 25px; height: 25px; flex: 0 0 25px; margin-right: 4px; padding: 0; border: 0; border-radius: 5px; background: transparent; color: #9299a6; font-size: 17px; opacity: 0; }.file-row-wrap:hover .close-file,.file-row-wrap.active .close-file,.close-file:focus-visible { opacity: 1; }.close-file:hover { background: #e4e8f1; color: #b64e48; }.recent-row { width: 100%; display: flex; align-items: center; gap: 9px; padding: 8px 9px; border: 0; border-radius: 6px; background: transparent; color: #777f8c; text-align: left; font-size: 11px; }.recent-row:hover,.recent-row.active { background: #f0f2f7; }.recent-dot { color: #a1a8b4; font-size: 12px; }.file-icon { width: 21px; height: 21px; display: grid; place-items: center; border-radius: 5px; background: #f0f1f4; color: #737b89; font: 700 9px ui-monospace, monospace; }.file-row-wrap.active .file-icon { background: #dce5ff; color: #4266d4; }.file-name { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .viewer-panel { min-width: 0; min-height: 0; display: flex; flex-direction: column; background: #fff; }.document-bar { min-height: 61px; display: flex; align-items: center; justify-content: space-between; padding: 10px 23px; border-bottom: 1px solid var(--line); }.doc-title { max-width: 70vw; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: #343943; font-size: 13px; font-weight: 600; }.doc-subtitle { max-width: 70vw; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; margin-top: 4px; color: #a1a7b2; font-size: 10px; }.document-content { flex: 1; min-height: 0; overflow: auto; }.mark-toolbar { min-height: 40px; display: flex; align-items: center; gap: 7px; padding: 5px 17px; border-bottom: 1px solid var(--line); color: #8a919e; font-size: 10px; }.mark-toolbar label { display: flex; align-items: center; gap: 5px; margin-left: auto; }.mark-toolbar input { width: 23px; height: 23px; padding: 1px; border: 1px solid var(--line); border-radius: 5px; background: #fff; cursor: pointer; }.toolbar-error { overflow: hidden; max-width: 210px; color: #bf5a52; text-overflow: ellipsis; white-space: nowrap; }.statusbar { height: 27px; flex: 0 0 27px; padding: 0 17px; display: flex; justify-content: space-between; align-items: center; border-top: 1px solid var(--line); color: #9aa1ad; font-size: 10px; }.empty-state { height: 100%; min-height: 260px; display: flex; flex-direction: column; justify-content: center; align-items: center; gap: 12px; padding: 26px; color: #9299a6; text-align: center; font-size: 12px; }.empty-state p { max-width: 340px; margin: 0; line-height: 1.7; }.empty-icon { width: 40px; height: 40px; display: grid; place-items: center; border: 1px solid #e9ebef; border-radius: 12px; color: #8290ad; font-size: 18px; }.spinner { width: 20px; height: 20px; border: 2px solid #e5e9f2; border-top-color: var(--accent); border-radius: 50%; animation: spin .7s linear infinite; }@keyframes spin { to { transform: rotate(360deg); } }
  .marks-list { position: relative; z-index: 5; flex: 1; overflow: auto; padding: 5px 8px; }.mark-card { display: flex; align-items: flex-start; margin: 8px 0; border: 1px solid #efcaca; border-radius: 2px; background: #fff; }.mark-card:hover { border-color: #dc6666; background: #fffafa; }.mark-card.orphan { border-color: #e5b476; background: #fff8f0; }.mark-card.active-note { border-color: #d84343; background: #fff1f1; box-shadow: 0 0 0 1px #d8434322; }.mark-open { min-width: 0; flex: 1; display: flex; flex-direction: column; align-items: flex-start; gap: 6px; padding: 11px 10px; border: 0; background: transparent; text-align: left; }.mark-open:disabled { cursor: default; }.mark-note { color: #303744; font-size: 12px; line-height: 1.55; white-space: pre-wrap; overflow-wrap: anywhere; }.note-actions-inline { display: flex; flex: 0 0 auto; gap: 1px; padding: 3px; }.delete-mark,.edit-mark { width: 26px; height: 26px; padding: 0; border: 0; border-radius: 5px; background: transparent; color: #8f96a2; font-size: 15px; }.delete-mark:hover { color: #c95f57; background: #fff0ef; }.edit-mark:hover { color: #4569d3; background: #edf1ff; }.mark-error { padding: 8px; color: #b85b53; font-size: 10px; line-height: 1.5; }.marks-empty { height: 100%; display: flex; flex-direction: column; justify-content: center; align-items: center; padding: 20px; color: #9aa1ad; text-align: center; }.mark-symbol { width: 34px; height: 34px; display: grid; place-items: center; margin-bottom: 12px; border: 1px solid var(--line); border-radius: 10px; color: #8b96ad; }.marks-empty strong { color: #717886; font-size: 12px; font-weight: 600; }
</style>
