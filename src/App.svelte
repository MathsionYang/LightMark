<script lang="ts">
  import "./styles/tokens.css";
  import "./styles/app.css";
  import { onMount } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { invoke } from "@tauri-apps/api/core";
  import { open, save } from "@tauri-apps/plugin-dialog";
  import { fileName, getFileType } from "./lib/fileTypes";
  import type { ViewerKind } from "./lib/fileTypes";
  import TextViewer from "./viewers/TextViewer.svelte";
  import CodeViewer from "./viewers/CodeViewer.svelte";
  import MarkdownViewer from "./viewers/MarkdownViewer.svelte";
  import PdfViewer from "./viewers/PdfViewer.svelte";
  import DocxViewer from "./viewers/DocxViewer.svelte";
  import HelpDialog from "./components/HelpDialog.svelte";
  import AiSettingsDialog from "./components/AiSettingsDialog.svelte";
  import AiReviewDialog from "./components/AiReviewDialog.svelte";
  import ComparePane from "./components/ComparePane.svelte";
  import { createDocxAnchor, resolveDocxAnchor } from "./marks/docxAnchor";
  import { createTextAnchor, decorateTextRanges, markdownQuoteRange, markdownSelectionOffsets, rangeForOffsets, resolveTextAnchor, selectedQuote, selectionOffsets, type ResolvedAnchor } from "./marks/anchor";
  import { createMark, emptySidecar, readSidecar, updateNoteMark, writeSidecar, visibleNotes } from "./marks/store";
  import type { Mark, MarkFormat, Sidecar } from "./marks/types";
  import type { PdfAnchor } from "./marks/types";
import { updatePdfFileOrphans } from "./marks/pdfAnchor";
  import { addRecentFile, parseRecentFiles, RECENT_FILES_KEY, removeRecentFiles } from "./lib/recentFiles";
  import { findTextMatches } from "./lib/documentSearch";
  import { translate, type Language, type TranslationKey } from "./lib/i18n";
  import { readAiConfig, writeAiConfig, type AiConfig } from "./lib/ai";

  type FileEntry = { path: string; name: string };
  type WindowResizeDirection = "East" | "North" | "NorthEast" | "NorthWest" | "South" | "SouthEast" | "SouthWest" | "West";
  let files = $state<FileEntry[]>([]);
  let recentFiles = $state<string[]>([]);
  let recentSelectionMode = $state(false);
  let selectedRecentPaths = $state<string[]>([]);
  let selectedPath = $state("");
  let content = $state("");
  let docxBytes = $state<ArrayBuffer | null>(null);
  let docxText = $state("");
  let pdfFileSize = $state(0);
  let pdfFileUnchanged = $state(true);
  let pdfRegionMode = $state(false);
  let pdfZoom = $state(1);
  let pdfPageCount = $state(0);
  let pdfJumpRequest = $state<{ page: number; token: number } | null>(null);
  let leftSidebarCollapsed = $state(false);
  let rightSidebarCollapsed = $state(false);
  let theme = $state<"light" | "dark">("light");
  let language = $state<Language>("zh");
  let firstRunOpen = $state(false);
  let firstRunReady = $state(false);
  let welcomeFrame = $state<HTMLIFrameElement | null>(null);
  let helpOpen = $state(false);
  let aiSettingsOpen = $state(false);
  let aiReviewOpen = $state(false);
  let aiConfig = $state<AiConfig>({ enabled: false, provider: "OpenAI compatible", baseUrl: "https://api.openai.com/v1", model: "gpt-4o-mini", apiKey: "", temperature: 0.2, maxTokens: 1200 });
  let compareOpen = $state(false);
  let comparePath = $state("");
  let compareLayout = $state<"horizontal" | "vertical">("horizontal");
  let compareOutlineItems = $state<Array<{ level: number; title: string; index: number }>>([]);
  let readProgress = $state(0);
  let rightTab = $state<"notes" | "outline">("notes");
  let noteSearch = $state("");
  let noteTypeFilter = $state("all");
  let noteColorFilter = $state("all");
  let docxOutlineItems = $state<Array<{ level: number; title: string; index: number }>>([]);
  let documentSearchOpen = $state(false);
  let documentSearchQuery = $state("");
  let documentSearchIndex = $state(0);
  let documentSearchInput = $state<HTMLInputElement | null>(null);
  let documentSearchRects = $state<Array<{ left: number; top: number; width: number; height: number; index: number }>>([]);
  let documentSearchSize = $state({ width: 0, height: 0 });
  let documentSearchFrame = 0;
  let windowIsMaximized = $state(false);
  let closePromptOpen = $state(false);
  let closePromptError = $state("");
  let saveCloseButton = $state<HTMLButtonElement | null>(null);
  const appWindow = getCurrentWindow();
  let unlistenWindowClose: (() => void) | null = null;
  let unlistenWindowResize: (() => void) | null = null;
  let unlistenWebviewDrop: (() => void) | null = null;
  let pdfSelection: { anchor: PdfAnchor; quote: string } | null = null;
  let viewer = $state<ViewerKind>("unsupported");
  let message = $state("");
  let busy = $state(false);
  let viewerRoot = $state<HTMLDivElement | null>(null);
  let marks = $state<Mark[]>([]);
  let sidecar = $state<Sidecar | null>(null);
  let activeColor = $state("#ffe58f");
  let markError = $state("");
  let shareStatus = $state<{ type: "success" | "error"; text: string } | null>(null);
  let shareBusy = $state(false);
  let fileDragActive = $state(false);
  let decorationRun = 0;
  let viewerRenderVersion = $state(0);
  type TextSelectionSnapshot = { kind: "text"; start: number; end: number; quote: string; path: string; source: string };
  type DocxSelectionSnapshot = { kind: "docx"; start: number; end: number; quote: string; path: string; source: string };
  type PdfSelectionSnapshot = { kind: "pdf"; anchor: PdfAnchor; quote: string; path: string; source: string };
  type SelectionSnapshot = TextSelectionSnapshot | DocxSelectionSnapshot | PdfSelectionSnapshot;
  let contextMenu = $state<{ x: number; y: number; selection: SelectionSnapshot | null; highlightIds: string[]; unmappedQuote: string; pdf: boolean } | null>(null);
  let floatingBar = $state<{ x: number; y: number; selection: SelectionSnapshot } | null>(null);
  let noteDraft = $state<{ selection: SelectionSnapshot; text: string; markId?: string } | null>(null);
  let activeNoteId = $state<string | null>(null);
  let saving = $state(false);
  let navigationRun = 0;
  let hoverNoteId = $state<string | null>(null);
  let workspaceRoot: HTMLDivElement;
  let marksListRoot = $state<HTMLDivElement | null>(null);
  let connectorPaths = $state<{ id: string; path: string; color: string }[]>([]);
  const allAnnotations = $derived(marks);
  const notes = $derived(visibleNotes(marks));
  const annotations = $derived(allAnnotations.filter((mark) => {
    const query = noteSearch.trim().toLocaleLowerCase();
    const textMatches = !query || `${mark.note} ${mark.anchor.textQuote}`.toLocaleLowerCase().includes(query);
    const typeMatches = noteTypeFilter === "all" || mark.type === noteTypeFilter;
    const colorMatches = noteColorFilter === "all" || mark.color.toLowerCase() === noteColorFilter;
    return textMatches && typeMatches && colorMatches;
  }));
  const annotationGroups = $derived(groupNotesByPage(annotations));
  const primaryOutlineItems = $derived(viewer === "markdown" ? extractMarkdownOutline(content) : viewer === "docx" ? docxOutlineItems : []);
  const outlineItems = $derived([
    ...primaryOutlineItems.map((item) => ({ ...item, source: "primary" as const })),
    ...(compareOpen ? compareOutlineItems.map((item) => ({ ...item, source: "compare" as const })) : []),
  ]);
  const documentSearchMatches = $derived(findTextMatches(docxText, documentSearchQuery));
  const highlightColors = ["#ffb3b3", "#ffe58f", "#b7eb8f", "#b3d4ff"];
  const tr = (key: TranslationKey, values: Record<string, string | number> = {}) => translate(language, key, values);

  onMount(() => {
    try { recentFiles = parseRecentFiles(localStorage.getItem(RECENT_FILES_KEY)); }
    catch { recentFiles = []; }
    try {
      const savedTheme = localStorage.getItem("lightmark.theme");
      if (savedTheme === "light" || savedTheme === "dark") theme = savedTheme;
    } catch { /* Theme persistence is optional when local storage is unavailable. */ }
    try {
      const savedLanguage = localStorage.getItem("lightmark.language");
      if (savedLanguage === "zh" || savedLanguage === "en") language = savedLanguage;
    } catch { /* Language persistence is optional when local storage is unavailable. */ }
    try { firstRunOpen = localStorage.getItem("lightmark.welcome.dismissed") !== "true"; }
    catch { firstRunOpen = true; }
    aiConfig = readAiConfig();
    firstRunReady = true;

    const handleWelcomeMessage = (event: MessageEvent) => {
      if (event.source !== welcomeFrame?.contentWindow || typeof event.data !== "object" || event.data === null) return;
      if (event.data.type === "lightmark-language" && (event.data.language === "zh" || event.data.language === "en")) {
        language = event.data.language;
      } else if (event.data.type === "lightmark-start") {
        try {
          if (event.data.dontShowAgain === true) localStorage.setItem("lightmark.welcome.dismissed", "true");
          else localStorage.removeItem("lightmark.welcome.dismissed");
        } catch { /* Welcome preference is optional when local storage is unavailable. */ }
        firstRunOpen = false;
      }
    };
    window.addEventListener("message", handleWelcomeMessage);
    const observer = new ResizeObserver(() => {
      updateConnectors();
      updateReadProgress();
    });
    if (workspaceRoot) observer.observe(workspaceRoot);
    if (viewerRoot) observer.observe(viewerRoot);
    if (marksListRoot) observer.observe(marksListRoot);
    window.addEventListener("resize", updateConnectors);
    let disposed = false;
    void getCurrentWebview().onDragDropEvent((event) => {
      if (event.payload.type === "enter") fileDragActive = true;
      else if (event.payload.type === "leave") fileDragActive = false;
      else if (event.payload.type === "drop") {
        fileDragActive = false;
        void openDroppedPaths(event.payload.paths);
      }
    }).then((unlisten) => {
      if (disposed) unlisten();
      else unlistenWebviewDrop = unlisten;
    }).catch(() => {
      /* Native file drop may be unavailable outside a Tauri desktop webview. */
    });
    void appWindow.isMaximized().then((maximized) => { windowIsMaximized = maximized; });
    void appWindow.onResized(async () => { windowIsMaximized = await appWindow.isMaximized(); }).then((unlisten) => { unlistenWindowResize = unlisten; });
    void appWindow.onCloseRequested((event) => {
      event.preventDefault();
      closePromptError = shareBusy ? `${tr("shareProcessing")} ${tr("closeWindow")}.` : "";
      closePromptOpen = true;
    }).then((unlisten) => { unlistenWindowClose = unlisten; });
    return () => {
      observer.disconnect();
      window.removeEventListener("resize", updateConnectors);
      window.removeEventListener("message", handleWelcomeMessage);
      disposed = true;
      fileDragActive = false;
      unlistenWebviewDrop?.();
      unlistenWindowClose?.();
      unlistenWindowResize?.();
    };
  });

  $effect(() => {
    document.documentElement.dataset.theme = theme;
    try { localStorage.setItem("lightmark.theme", theme); }
    catch { /* Theme persistence is optional when local storage is unavailable. */ }
  });

  $effect(() => {
    document.documentElement.lang = language === "zh" ? "zh-CN" : "en-US";
    try { localStorage.setItem("lightmark.language", language); }
    catch { /* Language persistence is optional when local storage is unavailable. */ }
    if (firstRunOpen) welcomeFrame?.contentWindow?.postMessage({ type: "lightmark-set-language", language }, "*");
  });

  $effect(() => {
    if (viewer !== "markdown" && viewer !== "docx" && rightTab === "outline") rightTab = "notes";
  });

  const extension = $derived(selectedPath.split(".").pop()?.toLowerCase() ?? "");
  const currentName = $derived(selectedPath ? fileName(selectedPath) : "");
  const aiReviewText = $derived(viewer === "docx" ? docxText : viewer === "text" || viewer === "markdown" || viewer === "code" ? content : "");
  const displayedTextLength = $derived(viewer === "docx" ? docxText.length : content.length);
  const fileKindLabel = $derived(viewer === "docx" ? (extension === "doc" ? "DOC" : "DOCX") : viewer === "unsupported" ? "" : viewer.toUpperCase());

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
      else message = tr("folderNoSupported");
    } catch (error) {
      message = tr("folderReadFailed", { error: String(error) });
    } finally { busy = false; }
  }

  async function openDroppedPaths(paths: string[]) {
    if (busy || saving || shareBusy || !paths.length) return;
    const droppedFiles: FileEntry[] = [];
    for (const path of paths) {
      try {
        droppedFiles.push(...await invoke<FileEntry[]>("list_supported_files", { path }));
        continue;
      } catch {
        if (getFileType(path) !== "unsupported") droppedFiles.push({ path, name: fileName(path) });
      }
    }
    const uniqueDroppedFiles = [...new Map(droppedFiles.map((file) => [file.path.toLocaleLowerCase(), file])).values()];
    if (!uniqueDroppedFiles.length) {
      shareStatus = { type: "error", text: tr("noSupportedDrop") };
      return;
    }
    const mergedFiles = new Map(files.map((file) => [file.path.toLocaleLowerCase(), file]));
    for (const file of uniqueDroppedFiles) mergedFiles.set(file.path.toLocaleLowerCase(), file);
    files = [...mergedFiles.values()];
    await loadFile(uniqueDroppedFiles[0].path);
  }

  function toggleRecentSelectionMode() {
    recentSelectionMode = !recentSelectionMode;
    if (!recentSelectionMode) selectedRecentPaths = [];
  }

  function toggleRecentPath(path: string) {
    selectedRecentPaths = selectedRecentPaths.includes(path)
      ? selectedRecentPaths.filter((selectedPath) => selectedPath !== path)
      : [...selectedRecentPaths, path];
  }

  function toggleSelectAllRecent() {
    selectedRecentPaths = selectedRecentPaths.length === recentFiles.length ? [] : [...recentFiles];
  }

  function deleteSelectedRecent() {
    if (!selectedRecentPaths.length) return;
    recentFiles = removeRecentFiles(recentFiles, selectedRecentPaths);
    selectedRecentPaths = [];
    recentSelectionMode = false;
    try { localStorage.setItem(RECENT_FILES_KEY, JSON.stringify(recentFiles)); }
    catch { /* Recent history is optional when local storage is unavailable. */ }
  }

  async function exportCurrentSharePackage() {
    if (!selectedPath || busy || saving || shareBusy) return;
    shareStatus = null;
    try {
      const destination = await save({
        title: `${tr("exportShare")} - LightMark`,
        defaultPath: `${currentName}.lightmark.zip`,
        filters: [{ name: `${tr("exportShare")} - LightMark`, extensions: ["zip"] }],
      });
      if (!destination) return;
      shareBusy = true;
      shareStatus = { type: "success", text: language === "zh" ? "正在打包原文件和标注…" : "Packaging the source file and annotations…" };
      await invoke("export_share_package", { path: selectedPath, destination });
      shareStatus = { type: "success", text: tr("packageExported", { path: destination }) };
    } catch (error) {
      shareStatus = { type: "error", text: `${tr("exportShare")} failed: ${String(error)}` };
    } finally {
      shareBusy = false;
    }
  }

  async function importSharePackage() {
    if (busy || saving || shareBusy) return;
    shareStatus = null;
    try {
      const selected = await open({
        title: `${tr("importShare")} - LightMark`,
        multiple: false,
        directory: false,
        filters: [{ name: `${tr("importShare")} - LightMark`, extensions: ["zip"] }],
      });
      if (typeof selected !== "string") return;
      shareBusy = true;
      shareStatus = { type: "success", text: language === "zh" ? "正在验证并导入分享包…" : "Validating and importing the package…" };
      const imported = await invoke<{ directory: string; filePath: string }>("import_share_package", { path: selected });
      files = [{ path: imported.filePath, name: fileName(imported.filePath) }, ...files.filter((file) => file.path !== imported.filePath)];
      shareStatus = { type: "success", text: tr("packageImported", { directory: imported.directory }) };
      await loadFile(imported.filePath);
    } catch (error) {
      shareStatus = { type: "error", text: `${tr("importShare")} failed: ${String(error)}` };
    } finally {
      shareBusy = false;
    }
  }

  async function loadFile(path: string) {
    contextMenu = null;
    noteDraft = null;
    activeNoteId = null;
    pdfSelection = null;
    pdfRegionMode = false;
    docxOutlineItems = [];
    closeDocumentSearch();
    docxBytes = null;
    docxText = "";
    selectedPath = path;
    viewer = getFileType(path);
    if (viewer === "docx" || viewer === "doc") {
      rightSidebarCollapsed = false;
      rightTab = "outline";
    }
    if (viewer === "unsupported") {
      content = "";
      pdfFileSize = 0;
      marks = [];
      sidecar = null;
      message = tr("unsupportedFile", { file: fileName(path) });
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
        rightSidebarCollapsed = false;
        rightTab = "outline";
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
          if (!pdfFileUnchanged) markError = tr("pdfChanged");
        } else {
          pdfFileUnchanged = true;
          marks = sidecar.marks;
          if (viewer !== "docx") await validateMarks(content, marks);
        }
      } catch (error) {
        sidecar = emptySidecar(path);
        marks = [];
        markError = tr("marksReadFailed", { error: String(error) });
      }
    } catch (error) {
      content = "";
      marks = [];
      sidecar = null;
      message = getFileType(path) === "doc" ? String(error) : tr("fileReadFailed", { error: String(error) });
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
    const headings = viewerRoot?.querySelectorAll<HTMLElement>(".docx-content h1, .docx-content h2, .docx-content h3, .docx-content h4, .docx-content h5, .docx-content h6");
    docxOutlineItems = [...(headings ?? [])].map((heading, index) => ({
      level: Number(heading.tagName.slice(1)),
      title: heading.textContent?.trim().replace(/\s+/g, " ") ?? "",
      index,
    }));
    rightSidebarCollapsed = false;
    rightTab = "outline";
    viewerRenderVersion++;
    const checked = await Promise.all(marks.map(async (mark) => mark.format === "docx"
      ? { ...mark, orphan: resolveDocxAnchor(source, mark.anchor as import("./marks/types").DocxAnchor).orphan }
      : mark));
    marks = checked;
    if (documentSearchOpen) scheduleDocumentSearchRects();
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

  function fileKind(filePath: string) {
    const kind = getFileType(filePath);
    if (kind === "unsupported") return "FILE";
    if (kind === "code") return "CODE";
    if (kind === "markdown") return "MD";
    if (kind === "text") return "TXT";
    return kind.toUpperCase();
  }

  function groupNotesByPage(items: Mark[]) {
    const groups: Array<{ page: number | null; items: Mark[] }> = [];
    const pages = new Map<number, Mark[]>();
    const other: Mark[] = [];
    for (const mark of items) {
      if (mark.format !== "pdf" || !("page" in mark.anchor)) {
        other.push(mark);
        continue;
      }
      const pageItems = pages.get(mark.anchor.page) ?? [];
      pageItems.push(mark);
      pages.set(mark.anchor.page, pageItems);
    }
    for (const [page, pageItems] of [...pages.entries()].sort(([left], [right]) => left - right)) groups.push({ page, items: pageItems });
    if (other.length) groups.push({ page: null, items: other });
    return groups;
  }

  function extractMarkdownOutline(source: string) {
    let order = 0;
    return source.split(/\r?\n/).flatMap((line) => {
      const heading = /^(#{1,6})\s+(.+?)\s*#*\s*$/.exec(line);
      return heading ? [{ level: heading[1].length, title: heading[2].replace(/[\*_`~\[\]]/g, "").trim(), index: order++ }] : [];
    });
  }

  function jumpToOutline(item: { level: number; title: string; index: number }) {
    const source = "source" in item ? item.source : "primary";
    const targetRoot = compareOpen
      ? workspaceRoot.querySelector<HTMLElement>(`[data-compare-pane='${source}'] .compare-pane-content`)
      : viewerRoot;
    const headings = targetRoot?.querySelectorAll<HTMLElement>("article.markdown h1, article.markdown h2, article.markdown h3, article.markdown h4, article.markdown h5, article.markdown h6, .docx-content h1, .docx-content h2, .docx-content h3, .docx-content h4, .docx-content h5, .docx-content h6");
    const target = headings?.[item.index];
    target?.scrollIntoView({ behavior: "smooth", block: "start" });
    if (target) rightSidebarCollapsed = false;
  }

  function updateDocumentSearchRects() {
    const surface = viewerRoot?.querySelector<HTMLElement>(".docx-content");
    if (!viewerRoot || !surface || viewer !== "docx" || !documentSearchOpen) {
      documentSearchRects = [];
      return;
    }
    const bounds = viewerRoot.getBoundingClientRect();
    documentSearchSize = { width: viewerRoot.scrollWidth, height: viewerRoot.scrollHeight };
    documentSearchRects = documentSearchMatches.flatMap((match, index) => {
      const range = rangeForOffsets(surface, match.start, match.end);
      if (!range) return [];
      return Array.from(range.getClientRects()).filter((rect) => rect.width > 0 && rect.height > 0).map((rect) => ({
        left: rect.left - bounds.left + viewerRoot!.scrollLeft,
        top: rect.top - bounds.top + viewerRoot!.scrollTop,
        width: rect.width,
        height: rect.height,
        index,
      }));
    });
  }

  function scheduleDocumentSearchRects() {
    if (documentSearchFrame) return;
    documentSearchFrame = requestAnimationFrame(() => {
      documentSearchFrame = 0;
      updateDocumentSearchRects();
    });
  }

  function jumpToDocumentSearch(index: number) {
    const match = documentSearchMatches[index];
    const surface = viewerRoot?.querySelector<HTMLElement>(".docx-content");
    if (!match || !surface) return;
    documentSearchIndex = index;
    const range = rangeForOffsets(surface, match.start, match.end);
    const target = range?.startContainer.parentElement?.closest<HTMLElement>("p, h1, h2, h3, h4, h5, h6, li, td, th, blockquote") ?? range?.startContainer.parentElement;
    target?.scrollIntoView({ behavior: "smooth", block: "center" });
    scheduleDocumentSearchRects();
  }

  function changeDocumentSearch(query: string) {
    documentSearchQuery = query;
    documentSearchIndex = 0;
    scheduleDocumentSearchRects();
    requestAnimationFrame(() => {
      if (findTextMatches(docxText, query).length) jumpToDocumentSearch(0);
    });
  }

  function moveDocumentSearch(direction: -1 | 1) {
    if (!documentSearchMatches.length) return;
    const next = (documentSearchIndex + direction + documentSearchMatches.length) % documentSearchMatches.length;
    jumpToDocumentSearch(next);
  }

  function openDocumentSearch() {
    if (viewer !== "docx") return;
    documentSearchOpen = true;
    requestAnimationFrame(() => {
      documentSearchInput?.focus();
      scheduleDocumentSearchRects();
    });
  }

  function closeDocumentSearch() {
    documentSearchOpen = false;
    documentSearchQuery = "";
    documentSearchIndex = 0;
    documentSearchRects = [];
  }

  function toggleTheme() {
    theme = theme === "light" ? "dark" : "light";
  }

  function toggleLanguage() {
    language = language === "zh" ? "en" : "zh";
  }

  function replayWelcome() {
    helpOpen = false;
    try { localStorage.removeItem("lightmark.welcome.dismissed"); }
    catch { /* Welcome preference is optional when local storage is unavailable. */ }
    firstRunOpen = true;
  }

  function onWelcomeLoad() {
    welcomeFrame?.contentWindow?.postMessage({ type: "lightmark-set-language", language }, "*");
  }

  function saveAiConfig(next: AiConfig) {
    aiConfig = next;
    try { writeAiConfig(next); } catch { /* AI settings are optional when local storage is unavailable. */ }
  }

  function openAiReview() {
    if (!selectedPath || !aiReviewText.trim()) return;
    aiReviewOpen = true;
  }

  async function applyAiReviewDrafts(drafts: Array<{ quote: string; note: string }>) {
    if (!sidecar || !selectedPath || !drafts.length) return;
    const source = aiReviewText;
    const format: MarkFormat = viewer === "docx" ? "docx" : viewer === "text" ? "text" : viewer === "markdown" ? "markdown" : "code";
    const additions = (await Promise.all(drafts.map(async (draft) => {
      const start = source.indexOf(draft.quote);
      if (start < 0) return null;
      const end = start + draft.quote.length;
      const anchor = viewer === "docx" ? createDocxAnchor(source, start, end) : await createTextAnchor(source, start, end);
      return { anchor, note: draft.note };
    }))).filter((item): item is { anchor: Mark["anchor"]; note: string } => item !== null);
    if (!additions.length) {
      markError = language === "zh" ? "AI 草稿中的原文无法在当前文档中定位。" : "The source quotes from the AI drafts could not be found in this document.";
      return;
    }
    saving = true;
    try {
      const nextMarks = [...sidecar.marks, ...additions.map((item) => createMark(format, "note", item.anchor, item.note, "#dc6666"))];
      sidecar = await writeSidecar(selectedPath, { ...sidecar, marks: nextMarks });
      marks = sidecar.marks;
      markError = "";
    } catch (error) {
      markError = language === "zh" ? `AI 批注保存失败：${String(error)}` : `Failed to save AI notes: ${String(error)}`;
    } finally {
      saving = false;
    }
  }

  async function openCompareDocument() {
    if (!selectedPath || busy || saving || shareBusy) return;
    const selected = await open({ multiple: false, directory: false });
    if (typeof selected !== "string" || selected === selectedPath) return;
    comparePath = selected;
    compareOpen = true;
  }

  function closeCompareDocument() {
    compareOpen = false;
    comparePath = "";
    compareOutlineItems = [];
  }

  function setCompareOutline(items: Array<{ level: number; title: string; index: number }>) {
    compareOutlineItems = items;
  }

  function updateReadProgress() {
    if (!viewerRoot) {
      readProgress = 0;
      return;
    }
    const scrollable = viewerRoot.scrollHeight - viewerRoot.clientHeight;
    readProgress = scrollable > 0 ? Math.min(100, Math.round((viewerRoot.scrollTop / scrollable) * 100)) : 100;
  }

  function selectionSnapshot(selection: SelectionSnapshot | null): SelectionSnapshot | null {
    if (!selection) return null;
    if (selection.kind === "pdf") {
      return { ...selection, path: selectedPath, source: selectedPath + ":" + pdfFileSize };
    }
    if (selection.kind === "docx") {
      return { ...selection, path: selectedPath, source: docxText };
    }
    return { ...selection, path: selectedPath, source: content };
  }

  function captureTextSelection(event: MouseEvent) {
    if (viewer === "pdf" || !viewerRoot) return;
    const target = event.target;
    if (target instanceof Element && target.closest(".float-bar, .selection-menu, .document-bar")) return;
    if (target instanceof Node && !viewerRoot.contains(target)) return;
    const selected = selectedRange();
    if (!selected) {
      floatingBar = null;
      return;
    }
    const selection = window.getSelection();
    if (!selection || selection.isCollapsed || !selection.rangeCount) return;
    const bounds = selection.getRangeAt(0).getBoundingClientRect();
    const snapshot = viewer === "docx"
      ? selectionSnapshot({ kind: "docx", ...selected, path: selectedPath, source: docxText })
      : selectionSnapshot({ kind: "text", ...selected, path: selectedPath, source: content });
    if (!snapshot) return;
    floatingBar = {
      x: Math.max(8, Math.min(bounds.left + bounds.width / 2 - 116, window.innerWidth - 246)),
      y: Math.max(8, bounds.top - 48),
      selection: snapshot,
    };
    contextMenu = null;
  }

  function capturePdfTextSelection(selection: { anchor: PdfAnchor; quote: string }, position: { x: number; y: number }) {
    pdfSelection = selection;
    const snapshot = selectionSnapshot({ kind: "pdf", ...selection, path: selectedPath, source: selectedPath + ":" + pdfFileSize });
    if (!snapshot || snapshot.kind !== "pdf") return;
    floatingBar = {
      x: Math.max(8, Math.min(position.x - 116, window.innerWidth - 246)),
      y: Math.max(8, position.y - 48),
      selection: snapshot,
    };
    contextMenu = null;
    markError = "";
  }

  function quickHighlight(color: string) {
    const selected = floatingBar?.selection;
    floatingBar = null;
    if (!selected) return;
    activeColor = color;
    void addMark("highlight", selected);
  }

  function quickNote() {
    const selected = floatingBar?.selection;
    floatingBar = null;
    if (selected) noteDraft = { selection: selected, text: "" };
  }

  async function copySelection() {
    const quote = floatingBar?.selection.quote;
    floatingBar = null;
    if (!quote) return;
    try { await navigator.clipboard.writeText(quote); }
    catch { markError = language === "zh" ? "无法复制选中文字，请检查系统剪贴板权限。" : "Unable to copy the selected text. Check clipboard permissions."; }
  }

  function pdfSelectionChanged(selection: { anchor: PdfAnchor; quote: string } | null, quote: string) {
    pdfSelection = selection;
    if (quote) markError = "";
  }

  function pdfRegionSelected(selection: { anchor: PdfAnchor; quote: string }, position: { x: number; y: number }) {
    pdfSelection = selection;
    floatingBar = null;
    if (busy || saving || message || !sidecar) return;
    contextMenu = {
      x: Math.max(8, Math.min(position.x, window.innerWidth - 210)),
      y: Math.max(8, Math.min(position.y, window.innerHeight - 190)),
      selection: { kind: "pdf", ...selection, path: selectedPath, source: selectedPath + ":" + pdfFileSize },
      highlightIds: [],
      unmappedQuote: "",
      pdf: true,
    };
    markError = "";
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
    floatingBar = null;
    if (busy || saving || message || !sidecar) return;
    const selected = viewer === "pdf" && pdfSelection
      ? pdfSelection
      : selectedRange();
    const quote = viewerRoot ? selectedQuote(viewerRoot) : "";
    const target = event.target instanceof Element ? event.target.closest<HTMLElement>("[data-lightmark-id]") : null;
    const highlightIds = marks.filter((mark) => mark.type === "highlight" && mark.id === target?.dataset.lightmarkId).map((mark) => mark.id);
    if (!selected && !highlightIds.length && !quote && viewer !== "pdf") {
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
      pdf: viewer === "pdf",
    };
    markError = "";
  }

  function togglePdfRegionMode() {
    pdfRegionMode = !pdfRegionMode;
    pdfSelection = null;
    window.getSelection()?.removeAllRanges();
    contextMenu = null;
    floatingBar = null;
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
    } catch (error) { markError = tr("saveMarkFailed", { error: String(error) }); }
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
    } catch (error) { markError = tr("deleteMarkFailed", { error: String(error) }); }
    finally { saving = false; }
  }

  function editNote(mark: Mark, event: MouseEvent) {
    event.stopPropagation();
    if (saving || mark.type !== "note") return;
    activeNoteId = mark.id;
    const selection: SelectionSnapshot = mark.format === "pdf"
      ? { kind: "pdf", anchor: mark.anchor as PdfAnchor, quote: (mark.anchor as PdfAnchor).selectionType === "region" ? tr("region", { page: (mark.anchor as PdfAnchor).page }) : mark.anchor.textQuote, path: selectedPath, source: selectedPath + ":" + pdfFileSize }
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
      if (!mark) throw new Error(tr("noteMissing"));
      const updated = updateNoteMark(mark, noteDraft.text);
      sidecar = await writeSidecar(selectedPath, {
        ...sidecar,
        marks: sidecar.marks.map((item) => item.id === updated.id ? updated : item),
      });
      marks = sidecar.marks;
      noteDraft = null;
      markError = "";
    } catch (error) { markError = tr("updateNoteFailed", { error: String(error) }); }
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
        markError = tr("sourceInvalid");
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
      markError = tr("sourceInvalid");
      return;
    }
    activeNoteId = mark.id;
    viewerRoot.querySelector<HTMLElement>(`[data-lightmark-id="${CSS.escape(mark.id)}"]`)?.scrollIntoView({ behavior: "smooth", block: "center" });
  }

  function dismissMenus(event: PointerEvent) {
    if (!(event.target instanceof Element) || !event.target.closest(".selection-menu")) contextMenu = null;
    if (!(event.target instanceof Element) || !event.target.closest(".float-bar")) floatingBar = null;
  }

  function handleKey(event: KeyboardEvent) {
    if (event.key === "Escape") {
      if (closePromptOpen) {
        closePromptOpen = false;
        closePromptError = "";
        return;
      }
      if (documentSearchOpen) {
        closeDocumentSearch();
        return;
      }
      contextMenu = null;
      floatingBar = null;
      if (!saving) noteDraft = null;
      if (pdfRegionMode) pdfRegionMode = false;
      return;
    }
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "f" && viewer === "docx") {
      event.preventDefault();
      openDocumentSearch();
      return;
    }
    const target = event.target;
    if (target instanceof HTMLElement && target.closest("input, textarea, select, [contenteditable='true']")) return;
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "o") {
      event.preventDefault();
      void chooseFile();
    } else if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "b") {
      event.preventDefault();
      rightSidebarCollapsed = !rightSidebarCollapsed;
    } else if ((event.ctrlKey || event.metaKey) && /^[1-4]$/.test(event.key)) {
      activeColor = highlightColors[Number(event.key) - 1];
    } else if (event.key === "F2" && activeNoteId) {
      const mark = marks.find((item) => item.id === activeNoteId && item.type === "note");
      if (mark) editNote(mark, new MouseEvent("click"));
    }
  }

  function suppressNativeContextMenu(event: MouseEvent) {
    event.preventDefault();
  }

  function openNoteDialog(dialog: HTMLDialogElement) {
    dialog.showModal();
    dialog.querySelector<HTMLTextAreaElement>("textarea")?.focus();
  }

  function openCloseDialog(dialog: HTMLDialogElement) {
    dialog.showModal();
    requestAnimationFrame(() => saveCloseButton?.focus());
  }

  function requestWindowClose() {
    closePromptError = "";
    closePromptOpen = true;
  }

  async function saveAndCloseWindow() {
    if (saving || shareBusy) {
      closePromptError = language === "zh" ? "分享包仍在处理，请等待操作完成后再关闭窗口。" : "The package is still processing. Wait for it to finish before closing the window.";
      return;
    }
    closePromptError = "";
    if (noteDraft) {
      if (!noteDraft.text.trim()) {
        closePromptError = tr("emptyNote");
        return;
      }
      const pendingDraft = noteDraft;
      await saveNoteDraft();
      if (noteDraft === pendingDraft) {
        closePromptError = markError || tr("noteSaveFailed");
        return;
      }
    }
    closePromptOpen = false;
    try {
      await appWindow.destroy();
    } catch (error) {
      closePromptOpen = true;
      closePromptError = language === "zh" ? `关闭窗口失败：${String(error)}` : `Failed to close the window: ${String(error)}`;
    }
  }

  async function discardDraftAndCloseWindow() {
    if (saving || shareBusy) {
      closePromptError = language === "zh" ? "分享包仍在处理，请等待操作完成后再关闭窗口。" : "The package is still processing. Wait for it to finish before closing the window.";
      return;
    }
    noteDraft = null;
    closePromptOpen = false;
    closePromptError = "";
    try {
      await appWindow.destroy();
    } catch (error) {
      closePromptOpen = true;
      closePromptError = language === "zh" ? `关闭窗口失败：${String(error)}` : `Failed to close the window: ${String(error)}`;
    }
  }

  async function minimizeWindow() {
    await appWindow.minimize();
  }

  async function toggleWindowMaximize() {
    await appWindow.toggleMaximize();
    windowIsMaximized = await appWindow.isMaximized();
  }

  async function startWindowResize(event: PointerEvent, direction: WindowResizeDirection) {
    if (event.button !== 0 || windowIsMaximized) return;
    event.preventDefault();
    await appWindow.startResizeDragging(direction);
  }
</script>

<svelte:head><title>LightMark</title><meta name="description" content="轻量本地文档查看器" /></svelte:head>
<svelte:window onpointerdown={dismissMenus} onmouseup={captureTextSelection} onkeydown={handleKey} onblur={() => contextMenu = null} oncontextmenu={suppressNativeContextMenu} />

<div class="app-shell" class:initializing={!firstRunReady}>
  <header class="topbar">
    <div class="brand titlebar-drag-region" data-tauri-drag-region>
      <span class="brand-mark" aria-hidden="true">L</span>
      <div class="brand-copy"><strong>LightMark</strong><span>{tr("localDocumentMarking")}</span></div>
    </div>
    <div class="titlebar-drag-space" data-tauri-drag-region aria-hidden="true"></div>
    <div class="topbar-actions">
      <button class="icon-button theme-toggle" aria-label={theme === "light" ? tr("switchToDark") : tr("switchToLight")} title={theme === "light" ? tr("darkTheme") : tr("lightTheme")} onclick={toggleTheme}>
        {#if theme === "light"}
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M20.2 15.1A8.5 8.5 0 0 1 8.9 3.8 8.7 8.7 0 1 0 20.2 15.1Z" /></svg>
        {:else}
          <svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="3.7" /><path d="M12 2v2m0 16v2M4.9 4.9l1.4 1.4m11.4 11.4 1.4 1.4M2 12h2m16 0h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4" /></svg>
        {/if}
      </button>
      <button class="language-toggle" aria-label={tr("languageLabel")} title={tr("languageLabel")} onclick={toggleLanguage}>{language === "zh" ? tr("languageEnglish") : tr("languageChinese")}</button>
      <button class="help-button" aria-label={tr("help")} title={tr("help")} onclick={() => helpOpen = true}>?</button>
      <button class="ai-config-button" aria-label={language === "zh" ? "AI 审阅配置" : "AI review settings"} title={language === "zh" ? "AI 审阅配置" : "AI review settings"} onclick={() => aiSettingsOpen = true}>AI</button>
      <button class="share-import-button" onclick={() => void importSharePackage()} disabled={busy || saving || shareBusy}>
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 15V3m0 0L7.5 7.5M12 3l4.5 4.5M4 13.5v5A2.5 2.5 0 0 0 6.5 21h11a2.5 2.5 0 0 0 2.5-2.5v-5" /></svg>
        <span>{tr("importShare")}</span>
      </button>
      <div class="window-controls" aria-label={tr("windowControls")}>
        <button class="window-control" aria-label={tr("minimize")} title={tr("minimize")} onclick={() => void minimizeWindow()}>
          <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3 8h10" /></svg>
        </button>
        <button class="window-control" aria-label={windowIsMaximized ? tr("restore") : tr("maximize")} title={windowIsMaximized ? tr("restore") : tr("maximize")} onclick={() => void toggleWindowMaximize()}>
          {#if windowIsMaximized}
            <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M5.5 4.5h6v6h-6zM4.5 6.5h-1v6h6v-1" /></svg>
          {:else}
            <svg viewBox="0 0 16 16" aria-hidden="true"><rect x="3.5" y="3.5" width="9" height="9" rx="0.5" /></svg>
          {/if}
        </button>
        <button class="window-control close-control" aria-label={tr("closeWindow")} title={tr("closeWindow")} onclick={requestWindowClose}>
          <svg viewBox="0 0 16 16" aria-hidden="true"><path d="m4 4 8 8m0-8-8 8" /></svg>
        </button>
      </div>
    </div>
  </header>

  <div class="workspace" class:left-collapsed={leftSidebarCollapsed} class:right-collapsed={rightSidebarCollapsed} bind:this={workspaceRoot}>
    <svg class="comment-connectors" aria-hidden="true">
      {#each connectorPaths as connector (connector.id)}
        <path class:active={hoverNoteId === connector.id || activeNoteId === connector.id} d={connector.path} stroke={connector.color} />
      {/each}
    </svg>
    <aside class="sidebar left">
      <div class="section-title">
        {#if !leftSidebarCollapsed}<span>{tr("openedFiles")} <span class="count">{files.length}</span></span>{/if}
        <button class="sidebar-toggle" aria-label={leftSidebarCollapsed ? tr("expandFileBar") : tr("collapseFileBar")} title={leftSidebarCollapsed ? tr("expandFileBar") : tr("collapseFileBar")} aria-expanded={!leftSidebarCollapsed} onclick={() => leftSidebarCollapsed = !leftSidebarCollapsed}>{leftSidebarCollapsed ? "›" : "‹"}</button>
      </div>
      <div class="open-actions">
        <button class="secondary" onclick={chooseFolder} disabled={busy || saving}>{tr("openFolder")}</button>
        <button class="primary" onclick={chooseFile} disabled={busy || saving}>＋ {tr("openFileShortcut")}</button>
      </div>
      {#if files.length}
        <nav class="file-list" aria-label={tr("fileList")}>
          {#each files as file (file.path)}
            <div class="file-row-wrap" class:active={file.path === selectedPath}>
            <button class="file-row" onclick={() => loadFile(file.path)} disabled={busy || saving} title={file.path}>
              <span class="file-icon kind-{getFileType(file.path)}" aria-hidden="true">
                {#if getFileType(file.path) === "code"}<span class="code-file-icon">&lt;/&gt;</span>
                {:else}<svg viewBox="0 0 20 22"><path d="M3.5 1.5h8l5 5v14h-13z" /><path d="M11.5 1.5v5h5" /></svg><span>{fileKind(file.path)}</span>{/if}
              </span>
              <span class="file-name">{file.name}</span>
            </button>
            <button class="close-file" aria-label={`${tr("closeFile")} ${file.name}`} title={tr("closeFile")} disabled={busy || saving} onclick={(event) => closeFile(file.path, event)}>×</button>
            </div>
          {/each}
        </nav>
      {/if}
      <div class="section-title recent-title">
        {#if !leftSidebarCollapsed}
          <span>{tr("recentFiles")} <span class="count">{recentFiles.length}</span></span>
          {#if recentFiles.length}
            <div class="recent-management">
              {#if recentSelectionMode}
                <span class="recent-selected-count">{tr("selectedRecentCount", {count: selectedRecentPaths.length})}</span>
                <button onclick={toggleSelectAllRecent}>{selectedRecentPaths.length === recentFiles.length ? tr("clearRecentSelection") : tr("selectAllRecent")}</button>
                <button class="recent-delete-selected" disabled={!selectedRecentPaths.length} onclick={deleteSelectedRecent}>{tr("deleteSelectedRecent")}</button>
              {:else}
                <button onclick={toggleRecentSelectionMode}>{tr("selectRecent")}</button>
              {/if}
            </div>
          {/if}
        {/if}
      </div>
      {#if recentFiles.length}
        <nav class="recent-list" aria-label={tr("recentFiles")}>
          {#each recentFiles as path (path)}
            <button class="recent-row" class:active={!recentSelectionMode && path === selectedPath} class:selected={recentSelectionMode && selectedRecentPaths.includes(path)} aria-pressed={recentSelectionMode ? selectedRecentPaths.includes(path) : path === selectedPath} onclick={() => recentSelectionMode ? toggleRecentPath(path) : void loadFile(path)} disabled={busy || saving} title={path}>
              {#if recentSelectionMode}<span class="recent-selection-check" aria-hidden="true">{selectedRecentPaths.includes(path) ? "✓" : ""}</span>{:else}<span class="recent-dot">↻</span>{/if}
              <span class="file-name">{fileName(path)}</span>
            </button>
          {/each}
        </nav>
      {/if}
    </aside>

    <main class="viewer-panel">
      {#if selectedPath && !message && viewer !== "unsupported"}
        <div class="document-bar">
          <div class="document-heading">
            <div class="document-title-row"><div class="doc-title" title={currentName}>{currentName}</div><span class="format-badge kind-{viewer}">{fileKindLabel}</span></div>
            <div class="doc-subtitle" title={selectedPath}>{selectedPath}</div>
          </div>
          <div class="document-tools">
            {#if viewer === "docx"}
              <button class="icon-button find-button" aria-label={tr("findDocument")} title={tr("findDocumentTitle")} onclick={openDocumentSearch}>
                <svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="10.8" cy="10.8" r="6.3" /><path d="m16 16 4.2 4.2" /></svg>
              </button>
            {/if}
            <button class="share-export-button" onclick={() => void exportCurrentSharePackage()} disabled={busy || saving || shareBusy} title={tr("packageTitle")}>
              <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 3v12m0 0 4.5-4.5M12 15l-4.5-4.5M4 14v5a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-5" /></svg>
              <span>{tr("exportShare")}</span>
            </button>
            <button class="compare-button" onclick={() => void openCompareDocument()} disabled={busy || saving || shareBusy} title={language === "zh" ? "打开对照文档" : "Open comparison document"}>⇄</button>
            {#if aiReviewText}
              <button class="ai-review-button" onclick={openAiReview} disabled={busy || saving || shareBusy} title={language === "zh" ? "使用 AI 生成审阅批注草稿" : "Generate AI review note drafts"}>AI ✓</button>
            {/if}
            {#if compareOpen}
              <div class="compare-layout-toggle" role="group" aria-label={language === "zh" ? "对照布局" : "Comparison layout"}>
                <button class:active={compareLayout === "horizontal"} onclick={() => compareLayout = "horizontal"} title={language === "zh" ? "左右布局" : "Side by side"}>▥</button>
                <button class:active={compareLayout === "vertical"} onclick={() => compareLayout = "vertical"} title={language === "zh" ? "上下布局" : "Stacked"}>▤</button>
                <button onclick={closeCompareDocument} title={language === "zh" ? "关闭对照" : "Close comparison"}>×</button>
              </div>
            {/if}
            <div class="color-swatches" aria-label={tr("highlightColors")}>
              {#each highlightColors as color, index (color)}
              <button class="color-swatch" class:selected={activeColor === color} style={`--swatch:${color}`} aria-label={tr("useColor", {index: index + 1})} title={tr("colorTitle", {index: index + 1})} onclick={() => activeColor = color}></button>
              {/each}
              <label class="custom-color" title={tr("customColor")}><input type="color" aria-label={tr("customColor")} bind:value={activeColor} /></label>
            </div>
            {#if viewer === "pdf"}
              <div class="zoom-control" aria-label={tr("zoomPdf")}>
                <button class="icon-button small" aria-label={tr("zoomOut")} title={tr("zoomOut")} disabled={pdfZoom <= 0.5} onclick={() => pdfZoom = Math.max(0.5, Number((pdfZoom - 0.1).toFixed(1)))}>−</button>
                <span>{Math.round(pdfZoom * 100)}%</span>
                <button class="icon-button small" aria-label={tr("zoomIn")} title={tr("zoomIn")} disabled={pdfZoom >= 2} onclick={() => pdfZoom = Math.min(2, Number((pdfZoom + 0.1).toFixed(1)))}>＋</button>
              </div>
            {/if}
            {#if viewer === "pdf" && pdfRegionMode}<span class="region-mode-note">{tr("regionHint")}</span>{/if}
            <span class="readonly-chip" title={tr("readOnlyTitle")}>{tr("readOnly")}</span>
          </div>
        </div>
      {/if}
      {#if markError && selectedPath}
        <div class="toolbar-error" role="status">{markError}</div>
      {/if}
      {#if shareStatus}
        <div class="share-status" class:error={shareStatus.type === "error"} role="status">{shareStatus.text}<button aria-label={tr("closeNotice")} onclick={() => shareStatus = null}>×</button></div>
      {/if}
      {#if compareOpen && comparePath}
        <div class:vertical={compareLayout === "vertical"} class="compare-overlay">
          <ComparePane path={selectedPath} {language} paneId="primary" onClose={closeCompareDocument} onOutline={() => undefined} />
          <ComparePane path={comparePath} {language} paneId="compare" onClose={closeCompareDocument} onOutline={setCompareOutline} />
        </div>
      {/if}
      <div class="document-content" role="region" aria-label={tr("documentContent")} bind:this={viewerRoot} oncontextmenu={openSelectionMenu} onscroll={() => { contextMenu = null; floatingBar = null; updateConnectors(); updateReadProgress(); scheduleDocumentSearchRects(); }}>
        {#if busy}<div class="empty-state"><span class="spinner"></span><p>{tr("readingFile")}</p></div>
        {:else if message}<div class="empty-state error-state"><div class="empty-icon">!</div><strong>{tr("cannotOpen")}</strong><p>{message}</p></div>
        {:else if !selectedPath}
          <section class="welcome">
            <div class="welcome-mark" aria-hidden="true">L</div>
            <p class="welcome-eyebrow">{tr("welcomeEyebrow")}</p>
            <h1>{tr("welcomeTitle")}</h1>
            <p class="welcome-copy">{tr("welcomeCopy")}</p>
            <div class="welcome-actions">
              <button class="primary" onclick={chooseFile} disabled={busy}>{tr("openFileShortcut")}</button>
              <button class="secondary" onclick={chooseFolder} disabled={busy}>{tr("openFolder")}</button>
            </div>
            <div class="format-badges" aria-label={tr("supportedFormats")}>
              {#each ["TXT", "Markdown", language === "zh" ? "代码" : "Code", "PDF", "DOCX", "DOC"] as format (format)}<span>{format}</span>{/each}
            </div>
            {#if recentFiles.length}
              <div class="welcome-recent">
                <div class="welcome-recent-heading"><span>{tr("recentFiles")}</span><span>{tr("recentCount", {count: Math.min(recentFiles.length, 5)})}</span></div>
                {#each recentFiles.slice(0, 5) as path (path)}
                  <button class="welcome-recent-row" onclick={() => loadFile(path)} title={path}><span class="welcome-recent-icon">{fileKind(path)}</span><span>{fileName(path)}</span><span class="recent-arrow">↗</span></button>
                {/each}
              </div>
            {/if}
          </section>
        {:else if viewer === "text"}<TextViewer {content} />
        {:else if viewer === "markdown"}<MarkdownViewer {content} onRendered={() => viewerRenderVersion++} />
        {:else if viewer === "code"}<CodeViewer {content} {extension} onRendered={() => viewerRenderVersion++} />
        {:else if viewer === "docx" && docxBytes}
          {#if documentSearchOpen}
            <div class="doc-search-panel" role="search" aria-label={tr("docSearch")}>
              <input bind:this={documentSearchInput} aria-label={tr("searchKeyword")} placeholder={tr("keywordPlaceholder")} value={documentSearchQuery} oninput={(event) => changeDocumentSearch(event.currentTarget.value)} onkeydown={(event) => { if (event.key === "Enter") { event.preventDefault(); moveDocumentSearch(event.shiftKey ? -1 : 1); } }} />
              <span class="search-count">{documentSearchQuery ? (documentSearchMatches.length ? `${documentSearchIndex + 1} / ${documentSearchMatches.length}` : tr("noResults")) : tr("enterKeyword")}</span>
              <button aria-label={tr("previousResult")} title={tr("previousResult")} disabled={!documentSearchMatches.length} onclick={() => moveDocumentSearch(-1)}>↑</button>
              <button aria-label={tr("nextResult")} title={tr("nextResult")} disabled={!documentSearchMatches.length} onclick={() => moveDocumentSearch(1)}>↓</button>
              <button aria-label={tr("closeSearch")} title={tr("closeSearch")} onclick={closeDocumentSearch}>×</button>
            </div>
          {/if}
          <DocxViewer data={docxBytes} {language} onRendered={onDocxRendered} onViewerError={(error) => message = error} />
          {#if documentSearchOpen}
            <div class="docx-search-overlay" aria-hidden="true" style={`width:${documentSearchSize.width}px;height:${documentSearchSize.height}px`}>
              {#each documentSearchRects as rect, rectIndex (`${rect.index}:${rectIndex}`)}
                <span class:current={rect.index === documentSearchIndex} style={`left:${rect.left}px;top:${rect.top}px;width:${rect.width}px;height:${rect.height}px`}></span>
              {/each}
            </div>
          {/if}
        {:else if viewer === "pdf" && viewerRoot}<PdfViewer path={selectedPath} fileSize={pdfFileSize} {marks} {activeNoteId} {language} fileUnchanged={pdfFileUnchanged} jumpRequest={pdfJumpRequest} scrollRoot={viewerRoot} bind:pageCount={pdfPageCount} bind:zoom={pdfZoom} bind:regionMode={pdfRegionMode} onSelection={pdfSelectionChanged} onTextSelection={capturePdfTextSelection} onRegionSelection={pdfRegionSelected} onAnchorValidation={pdfAnchorValidation} onViewerError={(error) => markError = error} />
        {/if}
      </div>
      <footer class="statusbar">
        <span>{viewer === "pdf" ? tr("pages", { count: pdfPageCount || 0 }) : displayedTextLength ? tr("characters", { count: displayedTextLength.toLocaleString() }) : ""}</span>
        <div class="reading-progress"><span>{tr("readingProgress")}</span><div class="progress-track"><span style={`width:${readProgress}%`}></span></div><strong>{readProgress}%</strong></div>
      </footer>
    </main>

    <aside class="sidebar right">
      <div class="section-title">
        {#if !rightSidebarCollapsed}<span>{rightTab === "notes" ? tr("annotations") : tr("outline")} <span class="count">{rightTab === "notes" ? allAnnotations.length : outlineItems.length}</span></span>{/if}
        <button class="sidebar-toggle" aria-label={rightSidebarCollapsed ? tr("expandAnnotationBar") : tr("collapseAnnotationBar")} title={rightSidebarCollapsed ? tr("expandAnnotationBar") : tr("collapseAnnotationBar")} aria-expanded={!rightSidebarCollapsed} onclick={() => rightSidebarCollapsed = !rightSidebarCollapsed}>{rightSidebarCollapsed ? "‹" : "›"}</button>
      </div>
      {#if !rightSidebarCollapsed}
        <div class="right-tabs" role="tablist" aria-label={tr("rightPanel")}>
          <button role="tab" aria-selected={rightTab === "notes"} class:active={rightTab === "notes"} onclick={() => rightTab = "notes"}>{tr("annotations")}</button>
          {#if viewer === "markdown" || viewer === "docx"}<button role="tab" aria-selected={rightTab === "outline"} class:active={rightTab === "outline"} onclick={() => rightTab = "outline"}>{tr("outline")}</button>{/if}
        </div>
        {#if rightTab === "notes"}
          <div class="note-filters">
            <label class="note-search"><svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="10.8" cy="10.8" r="6.3" /><path d="m16 16 4.2 4.2" /></svg><input aria-label={tr("searchAnnotations")} placeholder={tr("searchAnnotationPlaceholder")} bind:value={noteSearch} /></label>
            <div class="filter-row">
              <label><span>{tr("type")}</span><select aria-label={tr("filterType")} bind:value={noteTypeFilter}><option value="all">{tr("all")}</option><option value="note">{tr("note")}</option><option value="highlight">{tr("highlight")}</option></select></label>
              <label><span>{tr("color")}</span><select aria-label={tr("filterColor")} bind:value={noteColorFilter}><option value="all">{tr("all")}</option><option value="#dc6666">{tr("red")}</option>{#each highlightColors as color, index (color)}<option value={color}>{tr("highlightColor", {index: index + 1})}</option>{/each}</select></label>
            </div>
          </div>
          <div class="marks-list" bind:this={marksListRoot} onscroll={updateConnectors}>
            {#if markError}<div class="mark-error">{markError}</div>{/if}
            {#if annotations.length}
              {#each annotationGroups as group (group.page ?? "other")}
                {#if group.page !== null}<div class="page-group-heading">{tr("page", { page: group.page })}</div>{/if}
                {#each group.items as mark (mark.id)}
                  <div role="group" aria-label={mark.type === "note" ? `${tr("note")}: ${mark.note}` : `${tr("highlight")}: ${mark.anchor.textQuote}`} class="mark-card" class:orphan={mark.orphan} class:active-note={activeNoteId === mark.id} data-note-id={mark.id} style={`--annotation-color:${mark.color}`} onmouseenter={() => hoverNoteId = mark.id} onmouseleave={() => hoverNoteId = null}>
                    <button class="mark-open" onclick={() => jumpToMark(mark)} disabled={mark.orphan}>
                      <span class="annotation-type" class:highlight-type={mark.type === "highlight"}>{mark.type === "note" ? tr("note") : tr("highlight")}</span>
                      {#if mark.note}<span class="mark-note">{mark.note}</span>{/if}
                      {#if mark.orphan}<span class="orphan-label">{tr("invalidSource")}</span>{/if}
                      {#if mark.anchor.textQuote}<span class="mark-quote">{mark.anchor.textQuote}</span>{/if}
                      {#if !mark.anchor.textQuote && "page" in mark.anchor}<span class="mark-quote">{tr("region", { page: mark.anchor.page })}</span>{/if}
                    </button>
                    <div class="note-actions-inline">
                      {#if mark.type === "note"}<button class="edit-mark" aria-label={tr("editNote")} title={tr("editNoteShortcut")} disabled={saving} onclick={(event) => editNote(mark, event)}>✎</button>{/if}
                      <button class="delete-mark" aria-label={tr("deleteNote")} title={tr("deleteNote")} disabled={saving} onclick={() => removeMark(mark.id)}>×</button>
                    </div>
                  </div>
                {/each}
              {/each}
            {:else if allAnnotations.length}
              <div class="marks-empty"><strong>{tr("noMatchingAnnotations")}</strong><span>{tr("adjustFilters")}</span></div>
            {:else}
              <div class="marks-empty"><div class="mark-symbol">✳</div><strong>{tr("noAnnotations")}</strong><span>{tr("selectToAnnotate")}</span></div>
            {/if}
          </div>
        {:else}
          <nav class="outline-list" aria-label={tr("outline")}>
            {#if outlineItems.length}
              {#each outlineItems as item, itemIndex (`${item.source}:${item.index}`)}
                {#if compareOpen && (itemIndex === 0 || outlineItems[itemIndex - 1].source !== item.source)}
                  <div class="outline-source-label">{item.source === "primary" ? fileName(selectedPath) : fileName(comparePath)}</div>
                {/if}
                <button class={`outline-item level-${item.level}`} onclick={() => jumpToOutline(item)} title={item.title}><span>{item.title}</span></button>
              {/each}
            {:else}<div class="marks-empty"><strong>{tr("noHeadings")}</strong><span>{viewer === "docx" ? tr("wordHeadings") : tr("markdownHeadings")}</span></div>{/if}
          </nav>
        {/if}
      {/if}
    </aside>
  </div>
  <div class="resize-edge resize-north" role="presentation" onpointerdown={(event) => void startWindowResize(event, "North")}></div>
  <div class="resize-edge resize-west" role="presentation" onpointerdown={(event) => void startWindowResize(event, "West")}></div>
  <div class="resize-edge resize-east" role="presentation" onpointerdown={(event) => void startWindowResize(event, "East")}></div>
  <div class="resize-edge resize-south" role="presentation" onpointerdown={(event) => void startWindowResize(event, "South")}></div>
  <div class="resize-corner resize-north-west" role="presentation" onpointerdown={(event) => void startWindowResize(event, "NorthWest")}></div>
  <div class="resize-corner resize-north-east" role="presentation" onpointerdown={(event) => void startWindowResize(event, "NorthEast")}></div>
  <div class="resize-corner resize-south-west" role="presentation" onpointerdown={(event) => void startWindowResize(event, "SouthWest")}></div>
  <div class="resize-corner resize-south-east" role="presentation" onpointerdown={(event) => void startWindowResize(event, "SouthEast")}></div>
</div>

{#if fileDragActive}
  <div class="file-drop-overlay" aria-live="polite">
    <div class="file-drop-message">
      <span class="file-drop-icon" aria-hidden="true">↓</span>
      <strong>{language === "zh" ? "松开以打开文档或文件夹" : "Drop to open a document or folder"}</strong>
      <span>{language === "zh" ? "支持的文件会添加到左侧文件栏" : "Supported files will be added to the file list"}</span>
    </div>
  </div>
{/if}

{#if firstRunReady && firstRunOpen}
  <div class="first-run-overlay" role="dialog" aria-modal="true" aria-label={language === "zh" ? "LightMark 首次欢迎页" : "LightMark first-run welcome"}>
    <iframe
      bind:this={welcomeFrame}
      src="/splash-preview.html"
      title={language === "zh" ? "LightMark 欢迎页" : "LightMark welcome screen"}
      onload={onWelcomeLoad}
    ></iframe>
  </div>
{/if}

<HelpDialog open={helpOpen} {language} onClose={() => helpOpen = false} onReplayWelcome={replayWelcome} />
<AiSettingsDialog open={aiSettingsOpen} {language} config={aiConfig} onClose={() => aiSettingsOpen = false} onSave={saveAiConfig} />
<AiReviewDialog open={aiReviewOpen} {language} config={aiConfig} documentText={aiReviewText} onClose={() => aiReviewOpen = false} onApply={applyAiReviewDrafts} />

{#if contextMenu}
  <div class="selection-menu" role="group" aria-label={tr("selectionActions")} style={`left:${contextMenu.x}px;top:${contextMenu.y}px`}>
    {#if contextMenu.selection}
      <button disabled={saving} onclick={() => useMenuAction("highlight")}>{contextMenu.selection.kind === "pdf" && contextMenu.selection.anchor.selectionType === "region" ? tr("highlightRegion") : tr("highlightText")}</button>
      <button disabled={saving} onclick={() => useMenuAction("note")}>{contextMenu.selection.kind === "pdf" && contextMenu.selection.anchor.selectionType === "region" ? tr("noteRegion") : tr("addNote")}</button>
      <label>{tr("color")}<input aria-label={tr("highlightColors")} type="color" bind:value={activeColor} /></label>
    {/if}
    {#if contextMenu.pdf}
      <button class="region-menu-action" class:active={pdfRegionMode} disabled={saving} onclick={togglePdfRegionMode}>
        {pdfRegionMode ? tr("cancelRegion") : tr("regionAnnotation")}
      </button>
      {#if !contextMenu.selection}<span class="menu-hint">{tr("regionSelectionHint")}</span>{/if}
    {/if}
    {#if contextMenu.unmappedQuote}<span class="menu-hint">{tr("unmappedSelection")}</span>{/if}
    {#if contextMenu.highlightIds.length}
      <button class="remove-highlight" disabled={saving} onclick={() => {
        const id = contextMenu?.highlightIds[0];
        contextMenu = null;
        if (id) void removeMark(id);
      }}>{tr("removeHighlight")}</button>
    {/if}
  </div>
{/if}

{#if closePromptOpen}
  <dialog class="close-dialog" use:openCloseDialog aria-labelledby="close-dialog-title" oncancel={(event) => { event.preventDefault(); closePromptOpen = false; closePromptError = ""; }}>
    <div class="close-dialog-icon" aria-hidden="true"><svg viewBox="0 0 24 24"><path d="M12 3.5 20 7v5.5c0 4.2-3.1 7-8 8-4.9-1-8-3.8-8-8V7z" /><path d="m8.5 12 2.2 2.2 4.8-4.8" /></svg></div>
    <h2 id="close-dialog-title">{tr("closeLightMark")}</h2>
    <p>{noteDraft ? tr("saveDraftClose") : tr("savedMarksClose")}</p>
    {#if closePromptError}<div class="close-dialog-error" role="alert">{closePromptError}</div>{/if}
    <div class="close-dialog-actions">
      {#if noteDraft}<button class="discard-close" disabled={saving || shareBusy} onclick={() => void discardDraftAndCloseWindow()}>{tr("discardDraftClose")}</button>{/if}
      <button class="cancel-close" disabled={saving} onclick={() => { closePromptOpen = false; closePromptError = ""; }}>{tr("cancel")}</button>
      <button class="save-close" bind:this={saveCloseButton} disabled={saving || shareBusy} onclick={() => void saveAndCloseWindow()}>{shareBusy ? tr("shareProcessing") : saving ? tr("saving") : tr("saveAndClose")}</button>
    </div>
  </dialog>
{/if}

{#if floatingBar}
  <div class="float-bar" role="group" aria-label={tr("selectionActions")} style={`left:${floatingBar.x}px;top:${floatingBar.y}px`}>
    <span class="float-label">{tr("highlight")}</span>
    {#each highlightColors as color, index (color)}
      <button class="float-color" style={`--swatch:${color}`} aria-label={tr("useColor", {index: index + 1})} title={tr("colorTitle", {index: index + 1})} onclick={() => quickHighlight(color)}></button>
    {/each}
    <span class="float-divider"></span>
    <button class="float-action" onclick={quickNote}><span aria-hidden="true">✎</span> {tr("note")}</button>
    <button class="float-action copy-action" onclick={copySelection}><span aria-hidden="true">⧉</span> {tr("copy")}</button>
  </div>
{/if}

{#if noteDraft}
    <dialog class="note-dialog" use:openNoteDialog aria-labelledby="note-dialog-title" oncancel={(event) => { event.preventDefault(); if (!saving) noteDraft = null; }}>
      <h2 id="note-dialog-title">{noteDraft.markId ? tr("editNote") : tr("addNote")}</h2>
      <p class="note-source">{noteDraft.selection.quote}</p>
      <label for="note-input">{tr("annotationContent")}</label>
      <textarea id="note-input" rows="4" bind:value={noteDraft.text} placeholder={tr("notePlaceholder")} disabled={saving}></textarea>
      {#if markError}<p class="mark-error">{markError}</p>{/if}
      <div class="note-actions">
        <button disabled={saving} onclick={() => noteDraft = null}>{tr("cancel")}</button>
        <button class="primary" disabled={saving || !noteDraft.text.trim()} onclick={saveNoteDraft}>{saving ? tr("saving") : tr("saveNote")}</button>
      </div>
    </dialog>
{/if}
