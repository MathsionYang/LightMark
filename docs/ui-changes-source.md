# LightMark ?? UI ??????????

????????????????????????/???????????

???????????? LightMark ???????? DOM ???????????????????????????????????????????????????

???????????? SVG ????????????????????????????????? 8 ????????????? sidecar?

## ????

- `src/App.svelte`
- `src/marks/anchor.ts`
- `src/marks/store.ts`
- `src/lib/recentFiles.ts`
- `src/marks/store.test.mjs`
- `src/marks/anchor.test.mjs`
- `src/lib/recentFiles.test.mjs`
- `package.json`

## src/App.svelte

```svelte
<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { open } from "@tauri-apps/plugin-dialog";
  import { fileName, getFileType } from "./lib/fileTypes";
  import type { ViewerKind } from "./lib/fileTypes";
  import TextViewer from "./viewers/TextViewer.svelte";
  import CodeViewer from "./viewers/CodeViewer.svelte";
  import MarkdownViewer from "./viewers/MarkdownViewer.svelte";
  import { createTextAnchor, decorateTextRanges, markdownQuoteRange, markdownSelectionOffsets, resolveTextAnchor, selectedQuote, selectionOffsets, type ResolvedAnchor } from "./marks/anchor";
  import { createMark, emptySidecar, readSidecar, updateNoteMark, writeSidecar, visibleNotes } from "./marks/store";
  import type { Mark, MarkFormat, Sidecar } from "./marks/types";
  import { addRecentFile, parseRecentFiles, RECENT_FILES_KEY } from "./lib/recentFiles";

  type FileEntry = { path: string; name: string };
  let files = $state<FileEntry[]>([]);
  let recentFiles = $state<string[]>([]);
  let selectedPath = $state("");
  let content = $state("");
  let viewer = $state<ViewerKind>("unsupported");
  let message = $state("");
  let busy = $state(false);
  let viewerRoot: HTMLDivElement;
  let marks = $state<Mark[]>([]);
  let sidecar = $state<Sidecar | null>(null);
  let activeColor = $state("#ffe58f");
  let markError = $state("");
  let decorationRun = 0;
  let viewerRenderVersion = $state(0);
  type SelectionSnapshot = { start: number; end: number; quote: string; path: string; source: string };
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
      else message = "此文件夹中没有支持的 txt、md 或代码文件。";
    } catch (error) {
      message = `读取文件夹失败：${String(error)}`;
    } finally { busy = false; }
  }

  async function loadFile(path: string) {
    contextMenu = null;
    noteDraft = null;
    activeNoteId = null;
    selectedPath = path;
    viewer = getFileType(path);
    if (viewer === "unsupported") {
      content = "";
      marks = [];
      sidecar = null;
      message = `暂不支持 ${fileName(path)}。当前支持 TXT、Markdown 和常见代码文件。`;
      return;
    }
    busy = true;
    message = "";
    markError = "";
    try {
      content = await invoke<string>("read_text_file", { path });
      if (!files.some((file) => file.path === path)) files = [{ path, name: fileName(path) }, ...files];
      recentFiles = addRecentFile(recentFiles, path);
      try { localStorage.setItem(RECENT_FILES_KEY, JSON.stringify(recentFiles)); }
      catch { /* Recent history is optional when local storage is unavailable. */ }
      try {
        sidecar = (await readSidecar(path)) ?? emptySidecar(path);
        marks = sidecar.marks;
        await validateMarks(content, marks);
      } catch (error) {
        sidecar = emptySidecar(path);
        marks = [];
        markError = `无法读取标记文件：${String(error)}`;
      }
    } catch (error) {
      content = "";
      marks = [];
      sidecar = null;
      message = `无法读取文件：${String(error)}`;
    } finally { busy = false; }
  }

  async function validateMarks(source: string, items: Mark[]) {
    const checked = await Promise.all(items.map(async (mark) => ({
      ...mark,
      orphan: (await resolveTextAnchor(source, mark.anchor)).orphan,
    })));
    marks = checked;
  }

  $effect(() => {
    const root = viewerRoot;
    const source = content;
    const currentMarks = marks;
    const currentViewer = viewer;
    const selectedNote = activeNoteId;
    const renderVersion = viewerRenderVersion;
    void renderVersion;
    if (!root) return;
    const run = ++decorationRun;
    void (async () => {
      const ranges = new Map<string, ResolvedAnchor>();
      for (const mark of currentMarks) {
        const checked = await resolveTextAnchor(source, mark.anchor);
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
    if (!viewerRoot || !content) return null;
    return viewer === "markdown" ? markdownSelectionOffsets(viewerRoot, content) : selectionOffsets(viewerRoot, content);
  }

  function openSelectionMenu(event: MouseEvent) {
    // The document surface always owns its context menu, even for unmappable selections.
    event.preventDefault();
    contextMenu = null;
    if (busy || saving || message || !sidecar) return;
    const selected = selectedRange();
    const quote = selectedQuote(viewerRoot);
    const target = event.target instanceof Element ? event.target.closest<HTMLElement>("[data-lightmark-id]") : null;
    const highlightIds = marks.filter((mark) => mark.type === "highlight" && mark.id === target?.dataset.lightmarkId).map((mark) => mark.id);
    if (!selected && !highlightIds.length && !quote) {
      markError = "";
      return;
    }
    contextMenu = {
      x: Math.max(8, Math.min(event.clientX, window.innerWidth - 210)),
      y: Math.max(8, Math.min(event.clientY, window.innerHeight - 190)),
      selection: selected ? { ...selected, path: selectedPath, source: content } : null,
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
    if (saving || !sidecar || selected.path !== selectedPath || selected.source !== content) return;
    saving = true;
    const format: MarkFormat = viewer === "text" ? "text" : viewer === "markdown" ? "markdown" : "code";
    try {
      const anchor = await createTextAnchor(content, selected.start, selected.end);
      const mark = createMark(format, type, selected.start, selected.end, anchor, note.trim(), type === "note" ? "#dc6666" : activeColor);
      sidecar = await writeSidecar(selectedPath, { ...sidecar, marks: [...sidecar.marks, mark] });
      marks = sidecar.marks;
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
    noteDraft = {
      markId: mark.id,
      text: mark.note,
      selection: { start: mark.anchor.start, end: mark.anchor.end, quote: mark.anchor.textQuote, path: selectedPath, source: content },
    };
  }

  async function saveNoteDraft() {
    if (!noteDraft) return;
    if (!noteDraft.markId) {
      await addMark("note", noteDraft.selection, noteDraft.text);
      return;
    }
    if (!sidecar || saving || noteDraft.selection.path !== selectedPath || noteDraft.selection.source !== content) return;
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
    viewer = "unsupported";
    marks = [];
    sidecar = null;
    activeNoteId = null;
    markError = "";
    message = "";
  }

  async function jumpToMark(mark: Mark) {
    if (mark.orphan || !viewerRoot) return;
    const run = ++navigationRun;
    const source = content;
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
    <div class="actions">
      <button class="secondary" onclick={chooseFolder} disabled={busy || saving}>打开文件夹</button>
      <button class="primary" onclick={chooseFile} disabled={busy || saving}><span>＋</span> 打开文件</button>
    </div>
  </header>

  <div class="workspace" bind:this={workspaceRoot}>
    <svg class="comment-connectors" aria-hidden="true">
      {#each connectorPaths as connector (connector.id)}
        <path d={connector.path} stroke={connector.color} />
      {/each}
    </svg>
    <aside class="sidebar left">
      <div class="section-title"><span>打开的文件</span><span class="count">{files.length}</span></div>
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
        {/if}
      </div>
      <footer class="statusbar"><span>{content.length ? `${content.length.toLocaleString()} 字符` : ""}</span></footer>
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
  .brand, .actions { display: flex; align-items: center; gap: 11px; }.brand { font-weight: 700; letter-spacing: -.2px; }.brand-mark { display: grid; place-items: center; width: 27px; height: 27px; border-radius: 8px; background: #4c72e8; color: white; font-size: 16px; }
  button { font: inherit; cursor: pointer; }.actions button { border: 1px solid var(--line); border-radius: 7px; padding: 7px 12px; font-size: 12px; }.actions button:disabled { opacity: .55; cursor: wait; }.secondary { background: white; color: #505866; }.primary { background: #4c72e8; color: white; border-color: #4c72e8 !important; }.primary span { font-size: 16px; vertical-align: -1px; }
  .workspace { position: relative; flex: 1; min-height: 0; display: grid; grid-template-columns: 224px minmax(320px, 1fr) 250px; }.sidebar { position: relative; z-index: 1; background: #fbfbfc; display: flex; flex-direction: column; min-height: 0; }.left { border-right: 1px solid var(--line); }.right { border-left: 1px solid var(--line); }.section-title { height: 48px; flex: 0 0 48px; display: flex; align-items: center; justify-content: space-between; padding: 0 17px; color: #6f7683; font-size: 11px; font-weight: 700; letter-spacing: .5px; text-transform: uppercase; }.recent-title { border-top: 1px solid var(--line); }.count { padding: 2px 7px; border-radius: 10px; background: #f0f1f4; color: #89909d; font-size: 10px; }.file-list,.recent-list { overflow: auto; padding: 2px 8px; }.file-row-wrap { display: flex; align-items: center; margin: 2px 0; border-radius: 6px; }.file-row-wrap:hover { background: #f1f3f7; }.file-row-wrap.active { background: #edf1ff; color: #345bd0; }.file-row { flex: 1; min-width: 0; display: flex; align-items: center; gap: 9px; padding: 7px 6px 7px 9px; border: 0; border-radius: 6px; background: transparent; text-align: left; color: #5d6471; font-size: 12px; }.file-row:hover { background: transparent; }.close-file { width: 25px; height: 25px; flex: 0 0 25px; margin-right: 4px; padding: 0; border: 0; border-radius: 5px; background: transparent; color: #9299a6; font-size: 17px; opacity: 0; }.file-row-wrap:hover .close-file,.file-row-wrap.active .close-file,.close-file:focus-visible { opacity: 1; }.close-file:hover { background: #e4e8f1; color: #b64e48; }.recent-row { width: 100%; display: flex; align-items: center; gap: 9px; padding: 8px 9px; border: 0; border-radius: 6px; background: transparent; color: #777f8c; text-align: left; font-size: 11px; }.recent-row:hover,.recent-row.active { background: #f0f2f7; }.recent-dot { color: #a1a8b4; font-size: 12px; }.file-icon { width: 21px; height: 21px; display: grid; place-items: center; border-radius: 5px; background: #f0f1f4; color: #737b89; font: 700 9px ui-monospace, monospace; }.file-row-wrap.active .file-icon { background: #dce5ff; color: #4266d4; }.file-name { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .viewer-panel { min-width: 0; display: flex; flex-direction: column; background: #fff; }.document-bar { min-height: 61px; display: flex; align-items: center; justify-content: space-between; padding: 10px 23px; border-bottom: 1px solid var(--line); }.doc-title { max-width: 70vw; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: #343943; font-size: 13px; font-weight: 600; }.doc-subtitle { max-width: 70vw; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; margin-top: 4px; color: #a1a7b2; font-size: 10px; }.document-content { flex: 1; min-height: 0; overflow: auto; }.mark-toolbar { min-height: 40px; display: flex; align-items: center; gap: 7px; padding: 5px 17px; border-bottom: 1px solid var(--line); color: #8a919e; font-size: 10px; }.mark-toolbar label { display: flex; align-items: center; gap: 5px; margin-left: auto; }.mark-toolbar input { width: 23px; height: 23px; padding: 1px; border: 1px solid var(--line); border-radius: 5px; background: #fff; cursor: pointer; }.toolbar-error { overflow: hidden; max-width: 210px; color: #bf5a52; text-overflow: ellipsis; white-space: nowrap; }.statusbar { height: 27px; flex: 0 0 27px; padding: 0 17px; display: flex; justify-content: space-between; align-items: center; border-top: 1px solid var(--line); color: #9aa1ad; font-size: 10px; }.empty-state { height: 100%; min-height: 260px; display: flex; flex-direction: column; justify-content: center; align-items: center; gap: 12px; padding: 26px; color: #9299a6; text-align: center; font-size: 12px; }.empty-state p { max-width: 340px; margin: 0; line-height: 1.7; }.empty-icon { width: 40px; height: 40px; display: grid; place-items: center; border: 1px solid #e9ebef; border-radius: 12px; color: #8290ad; font-size: 18px; }.spinner { width: 20px; height: 20px; border: 2px solid #e5e9f2; border-top-color: var(--accent); border-radius: 50%; animation: spin .7s linear infinite; }@keyframes spin { to { transform: rotate(360deg); } }
  .marks-list { position: relative; z-index: 5; flex: 1; overflow: auto; padding: 5px 8px; }.mark-card { display: flex; align-items: flex-start; margin: 8px 0; border: 1px solid #efcaca; border-radius: 2px; background: #fff; }.mark-card:hover { border-color: #dc6666; background: #fffafa; }.mark-card.orphan { border-color: #e5b476; background: #fff8f0; }.mark-card.active-note { border-color: #d84343; background: #fff1f1; box-shadow: 0 0 0 1px #d8434322; }.mark-open { min-width: 0; flex: 1; display: flex; flex-direction: column; align-items: flex-start; gap: 6px; padding: 11px 10px; border: 0; background: transparent; text-align: left; }.mark-open:disabled { cursor: default; }.mark-note { color: #303744; font-size: 12px; line-height: 1.55; white-space: pre-wrap; overflow-wrap: anywhere; }.note-actions-inline { display: flex; flex: 0 0 auto; gap: 1px; padding: 3px; }.delete-mark,.edit-mark { width: 26px; height: 26px; padding: 0; border: 0; border-radius: 5px; background: transparent; color: #8f96a2; font-size: 15px; }.delete-mark:hover { color: #c95f57; background: #fff0ef; }.edit-mark:hover { color: #4569d3; background: #edf1ff; }.mark-error { padding: 8px; color: #b85b53; font-size: 10px; line-height: 1.5; }.marks-empty { height: 100%; display: flex; flex-direction: column; justify-content: center; align-items: center; padding: 20px; color: #9aa1ad; text-align: center; }.mark-symbol { width: 34px; height: 34px; display: grid; place-items: center; margin-bottom: 12px; border: 1px solid var(--line); border-radius: 10px; color: #8b96ad; }.marks-empty strong { color: #717886; font-size: 12px; font-weight: 600; }
</style>
```


## src/marks/anchor.ts

```typescript
import type { Mark } from "./types";

export type TextAnchor = {
  start: number;
  end: number;
  prefix: string;
  suffix: string;
  textQuote: string;
  textHash: string;
};

export type ResolvedAnchor = { start: number; end: number; orphan: boolean };

const CONTEXT_LENGTH = 32;

export async function createTextAnchor(source: string, start: number, end: number): Promise<TextAnchor> {
  if (!Number.isInteger(start) || !Number.isInteger(end) || start < 0 || end <= start || end > source.length) {
    throw new RangeError("Selection is outside the source text.");
  }
  const textQuote = source.slice(start, end);
  return {
    start,
    end,
    prefix: source.slice(Math.max(0, start - CONTEXT_LENGTH), start),
    suffix: source.slice(end, end + CONTEXT_LENGTH),
    textQuote,
    textHash: await hashText(textQuote),
  };
}

export async function resolveTextAnchor(source: string, anchor: TextAnchor): Promise<ResolvedAnchor> {
  if (!anchor.textQuote || await hashText(anchor.textQuote) !== anchor.textHash) {
    return { start: anchor.start, end: anchor.end, orphan: true };
  }
  const original = source.slice(anchor.start, anchor.end);
  if (original === anchor.textQuote && await hashText(original) === anchor.textHash) {
    return { start: anchor.start, end: anchor.end, orphan: false };
  }

  const matches: number[] = [];
  for (let at = source.indexOf(anchor.textQuote); at !== -1; at = source.indexOf(anchor.textQuote, at + 1)) matches.push(at);
  if (matches.length === 1) return { start: matches[0], end: matches[0] + anchor.textQuote.length, orphan: false };

  const contextual = matches.filter((at) => {
    const before = source.slice(Math.max(0, at - anchor.prefix.length), at);
    const after = source.slice(at + anchor.textQuote.length, at + anchor.textQuote.length + anchor.suffix.length);
    return before === anchor.prefix && after === anchor.suffix;
  });
  if (contextual.length === 1) return { start: contextual[0], end: contextual[0] + anchor.textQuote.length, orphan: false };
  return { start: anchor.start, end: anchor.end, orphan: true };
}

export function uniqueMarkdownRange(source: string, quote: string): { start: number; end: number } | null {
  if (!quote) return null;
  const start = source.indexOf(quote);
  if (start === -1 || source.indexOf(quote, start + 1) !== -1) return null;
  return { start, end: start + quote.length };
}

export function uniqueSourceRange(source: string, quote: string): { start: number; end: number } | null {
  if (!quote) return null;
  const start = source.indexOf(quote);
  if (start === -1 || source.indexOf(quote, start + 1) !== -1) return null;
  return { start, end: start + quote.length };
}

export function selectionOffsets(root: HTMLElement, source: string): { start: number; end: number; quote: string } | null {
  const selection = window.getSelection();
  if (!selection || selection.isCollapsed || selection.rangeCount === 0) return null;
  const range = selection.getRangeAt(0);
  if (!root.contains(range.startContainer) || !root.contains(range.endContainer)) return null;
  const before = document.createRange();
  before.selectNodeContents(root);
  before.setEnd(range.startContainer, range.startOffset);
  const quote = range.toString();
  const start = before.toString().length;
  if (!quote) return null;
  if (source.slice(start, start + quote.length) === quote) return { start, end: start + quote.length, quote };
  const mapped = uniqueSourceRange(source, quote);
  return mapped ? { ...mapped, quote } : null;
}

export function selectedQuote(root: HTMLElement): string {
  const selection = window.getSelection();
  if (!selection || selection.isCollapsed || selection.rangeCount === 0) return "";
  const range = selection.getRangeAt(0);
  if (!root.contains(range.startContainer) || !root.contains(range.endContainer)) return "";
  return range.toString();
}

export function markdownSelectionOffsets(root: HTMLElement, source: string): { start: number; end: number; quote: string } | null {
  const selection = window.getSelection();
  if (!selection || selection.isCollapsed || selection.rangeCount === 0) return null;
  const range = selection.getRangeAt(0);
  if (!root.contains(range.startContainer) || !root.contains(range.endContainer)) return null;
  const quote = range.toString();
  const mapped = uniqueMarkdownRange(source, quote) ?? uniqueSourceRange(source, quote);
  return mapped ? { ...mapped, quote } : null;
}

export function decorateTextRanges(root: HTMLElement, marks: Mark[], ranges: Map<string, ResolvedAnchor>, activeNoteId: string | null = null): void {
  const textSurface = root.querySelector<HTMLElement>("article.markdown, pre.code > code, pre.plain-text");
  if (!textSurface) return;
  root = textSurface;
  for (const existing of root.querySelectorAll<HTMLElement>("[data-lightmark-id]")) {
    const parent = existing.parentNode;
    if (!parent) continue;
    while (existing.firstChild) parent.insertBefore(existing.firstChild, existing);
    parent.removeChild(existing);
  }
  root.normalize();

  const decorations = marks
    .filter((mark) => !mark.orphan && ranges.has(mark.id))
    .map((mark) => ({ mark, range: ranges.get(mark.id)! }))
    .sort((a, b) => b.range.start - a.range.start);

  for (const { mark, range } of decorations) {
    const domRange = rangeForOffsets(root, range.start, range.end);
    if (!domRange || domRange.collapsed) continue;
    const wrapper = document.createElement("mark");
    wrapper.dataset.lightmarkId = mark.id;
    wrapper.dataset.lightmarkType = mark.type;
    wrapper.dataset.activeNote = String(mark.id === activeNoteId);
    wrapper.style.setProperty("--mark-color", mark.color);
    if (mark.type === "highlight") wrapper.style.backgroundColor = mark.color;
    wrapper.style.borderRadius = "2px";
    wrapper.style.color = "inherit";
    wrapper.append(domRange.extractContents());
    domRange.insertNode(wrapper);
  }
}

export function rangeForOffsets(root: HTMLElement, start: number, end: number): Range | null {
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  let node = walker.nextNode() as Text | null;
  let offset = 0;
  let startNode: Text | null = null;
  let startOffset = 0;
  let endNode: Text | null = null;
  let endOffset = 0;

  while (node) {
    const nextOffset = offset + node.length;
    if (!startNode && start >= offset && start <= nextOffset) {
      startNode = node;
      startOffset = start - offset;
    }
    if (end >= offset && end <= nextOffset) {
      endNode = node;
      endOffset = end - offset;
      break;
    }
    offset = nextOffset;
    node = walker.nextNode() as Text | null;
  }
  if (!startNode || !endNode) return null;
  const range = document.createRange();
  range.setStart(startNode, startOffset);
  range.setEnd(endNode, endOffset);
  return range;
}

export function resolveMarkdownDomRange(root: HTMLElement, quote: string): { start: number; end: number } | null {
  if (!quote) return null;
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  const nodes: Text[] = [];
  let text = "";
  let node = walker.nextNode() as Text | null;
  while (node) {
    nodes.push(node);
    text += node.data;
    node = walker.nextNode() as Text | null;
  }
  const start = text.indexOf(quote);
  if (start === -1 || text.indexOf(quote, start + 1) !== -1) return null;
  return { start, end: start + quote.length };
}

export function markdownQuoteRange(root: HTMLElement, quote: string): { start: number; end: number } | null {
  return resolveMarkdownDomRange(root, quote);
}

async function hashText(text: string): Promise<string> {
  const digest = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text));
  return `sha256:${Array.from(new Uint8Array(digest), (byte) => byte.toString(16).padStart(2, "0")).join("")}`;
}
```


## src/marks/store.ts

```typescript
import { invoke } from "@tauri-apps/api/core";
import type { Mark, MarkFormat, Sidecar } from "./types";

export async function readSidecar(filePath: string): Promise<Sidecar | null> {
  return invoke<Sidecar | null>("read_sidecar", { sourcePath: filePath });
}

export async function writeSidecar(filePath: string, sidecar: Sidecar): Promise<Sidecar> {
  return invoke<Sidecar>("write_sidecar", { sourcePath: filePath, sidecar });
}

export function createMark(format: MarkFormat, type: Mark["type"], start: number, end: number, anchor: Mark["anchor"], note = "", color = "#ffe58f"): Mark {
  const now = Date.now();
  return {
    id: crypto.randomUUID(),
    type,
    format,
    color,
    note,
    createdAt: now,
    updatedAt: now,
    anchor: { ...anchor, start, end },
  };
}

export function emptySidecar(filePath: string): Sidecar {
  return { version: 1, file: filePath.split(/[\\/]/).pop() ?? filePath, fileSize: 0, mtime: 0, marks: [] };
}

export function visibleNotes(marks: Mark[]): Mark[] {
  return marks.filter((mark) => mark.type === "note");
}

export function updateNoteMark(mark: Mark, note: string, updatedAt = Date.now()): Mark {
  if (mark.type !== "note") throw new TypeError("Only note marks can be edited.");
  const trimmed = note.trim();
  if (!trimmed) throw new RangeError("Note text cannot be empty.");
  return { ...mark, note: trimmed, updatedAt };
}
```


## src/lib/recentFiles.ts

```typescript
export const RECENT_FILES_KEY = "lightmark.recent-files.v1";
export const MAX_RECENT_FILES = 8;

export function addRecentFile(paths: string[], path: string): string[] {
  const normalized = path.trim();
  if (!normalized) return paths.slice(0, MAX_RECENT_FILES);
  return [normalized, ...paths.filter((entry) => entry.toLowerCase() !== normalized.toLowerCase())]
    .slice(0, MAX_RECENT_FILES);
}

export function parseRecentFiles(value: string | null): string[] {
  if (!value) return [];
  try {
    const parsed: unknown = JSON.parse(value);
    if (!Array.isArray(parsed)) return [];
    return parsed.filter((path): path is string => typeof path === "string" && path.trim().length > 0)
      .slice(0, MAX_RECENT_FILES);
  } catch {
    return [];
  }
}
```


## src/marks/store.test.mjs

```javascript
import assert from "node:assert/strict";
import test from "node:test";
import { updateNoteMark, visibleNotes } from "./store.ts";

test("right panel note entries exclude highlights", () => {
  const marks = [
    { id: "h1", type: "highlight", note: "" },
    { id: "n1", type: "note", note: "Remember this" },
    { id: "h2", type: "highlight", note: "" },
    { id: "n2", type: "note", note: "Second comment" },
  ];
  assert.deepEqual(visibleNotes(marks).map((mark) => mark.note), ["Remember this", "Second comment"]);
});

test("editing a note preserves its text anchor and refreshes its timestamp", () => {
  const mark = {
    id: "note-1", type: "note", format: "text", color: "#ff9999", note: "old", createdAt: 10,
    updatedAt: 11, anchor: { start: 5, end: 9, textQuote: "word", prefix: "a ", suffix: " b", textHash: "hash" },
  };
  const updated = updateNoteMark(mark, "  revised comment  ", 42);
  assert.equal(updated.note, "revised comment");
  assert.equal(updated.updatedAt, 42);
  assert.equal(updated.createdAt, 10);
  assert.strictEqual(updated.anchor, mark.anchor);
});
```


## src/marks/anchor.test.mjs

```javascript
import assert from "node:assert/strict";
import test from "node:test";
import { createTextAnchor, resolveTextAnchor, uniqueMarkdownRange, uniqueSourceRange } from "./anchor.ts";

test("creates a text anchor with offsets, quote, context, and a stable hash", async () => {
  const anchor = await createTextAnchor("alpha beta gamma", 6, 10);
  assert.equal(anchor.start, 6);
  assert.equal(anchor.end, 10);
  assert.equal(anchor.textQuote, "beta");
  assert.equal(anchor.prefix, "alpha ");
  assert.equal(anchor.suffix, " gamma");
  assert.match(anchor.textHash, /^sha256:[a-f0-9]{64}$/);
});

test("relocates a quote after preceding text changes when context identifies one match", async () => {
  const anchor = await createTextAnchor("before: needle :after", 8, 14);
  const resolved = await resolveTextAnchor("added text before: needle :after", anchor);
  assert.deepEqual(resolved, { start: 19, end: 25, orphan: false });
});

test("marks anchors orphaned when their quote is edited or duplicate matches are ambiguous", async () => {
  const anchor = await createTextAnchor("one target two", 4, 10);
  assert.equal((await resolveTextAnchor("one changed two", anchor)).orphan, true);
  const duplicate = await createTextAnchor("x target y", 2, 8);
  assert.equal((await resolveTextAnchor("target and target", duplicate)).orphan, true);
});

test("maps markdown selections only when the quote occurs once in source", () => {
  const source = "# Header\n\nA *unique phrase* here.";
  assert.deepEqual(uniqueMarkdownRange(source, "unique phrase"), { start: 13, end: 26 });
  assert.equal(uniqueMarkdownRange("same and same", "same"), null);
  assert.equal(uniqueMarkdownRange(source, "not present"), null);
});

test("maps a selected quote to its unique source occurrence and rejects ambiguous text", () => {
  assert.deepEqual(uniqueSourceRange("prefix selected phrase suffix", "selected phrase"), { start: 7, end: 22 });
  assert.equal(uniqueSourceRange("same phrase and same phrase", "same phrase"), null);
  assert.equal(uniqueSourceRange("source text", "missing"), null);
});
```


## src/lib/recentFiles.test.mjs

```javascript
import assert from "node:assert/strict";
import test from "node:test";
import { addRecentFile } from "./recentFiles.ts";

test("moves reopened files to the front and keeps each path once", () => {
  assert.deepEqual(addRecentFile(["a", "b", "c"], "b"), ["b", "a", "c"]);
});

test("limits the recent file list to eight entries", () => {
  const paths = Array.from({ length: 10 }, (_, index) => `file-${index}`);
  assert.deepEqual(addRecentFile(paths, "new-file"), ["new-file", ...paths.slice(0, 7)]);
});
```


## package.json

```json
{
  "name": "lightmark",
  "version": "0.1.0",
  "description": "",
  "type": "module",
  "scripts": {
    "dev": "vite dev",
    "build": "vite build",
    "test": "node --experimental-strip-types --test src/lib/fileTypes.test.mjs src/marks/anchor.test.mjs src/marks/store.test.mjs src/lib/recentFiles.test.mjs",
    "preview": "vite preview",
    "prepare": "svelte-kit sync || echo ''",
    "check": "svelte-kit sync && svelte-check --tsconfig ./tsconfig.json",
    "check:watch": "svelte-kit sync && svelte-check --tsconfig ./tsconfig.json --watch",
    "tauri": "tauri"
  },
  "license": "MIT",
  "dependencies": {
    "@tauri-apps/api": "^2",
    "@tauri-apps/plugin-dialog": "^2.8.4",
    "highlight.js": "^11.12.0",
    "marked": "^18.3.0"
  },
  "devDependencies": {
    "@sveltejs/adapter-static": "^3.0.10",
    "@sveltejs/kit": "^2.65.1",
    "@sveltejs/vite-plugin-svelte": "^7.1.2",
    "@tauri-apps/cli": "^2",
    "svelte": "^5.56.3",
    "svelte-check": "^4.6.0",
    "typescript": "~6.0.3",
    "vite": "^8.0.16"
  }
}
```


## ??

- `npm run check`????????
- `npm test`?11 ????
- `cargo test --manifest-path src-tauri/Cargo.toml`?3 ????
- `npm run tauri build`?MSI 1.78 MiB?NSIS 1.25 MiB?
- ????????txt/??/Markdown ???????????????????????????/??????? native context menu ????????????? Tauri IPC??? WebView2 ????????????
