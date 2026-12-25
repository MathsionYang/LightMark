<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { fileName, getFileType } from "../lib/fileTypes";
  import type { ViewerKind } from "../lib/fileTypes";
  import { readSidecar } from "../marks/store";
  import type { Mark } from "../marks/types";
  import TextViewer from "../viewers/TextViewer.svelte";
  import CodeViewer from "../viewers/CodeViewer.svelte";
  import MarkdownViewer from "../viewers/MarkdownViewer.svelte";
  import PdfViewer from "../viewers/PdfViewer.svelte";
  import DocxViewer from "../viewers/DocxViewer.svelte";
  import type { Language } from "../lib/i18n";

  let { path, language, paneId, onClose, onOutline }: {
    path: string;
    language: Language;
    paneId: "primary" | "compare";
    onClose: () => void;
    onOutline: (items: Array<{ level: number; title: string; index: number }>) => void;
  } = $props();
  let kind = $state<ViewerKind>("unsupported");
  let content = $state("");
  let docxBytes = $state<ArrayBuffer | null>(null);
  let fileSize = $state(0);
  let marks = $state<Mark[]>([]);
  let loading = $state(true);
  let error = $state("");
  let root = $state<HTMLDivElement | null>(null);
  let pageCount = $state(0);
  let zoom = $state(1);
  let regionMode = $state(false);
  let generation = 0;

  function publishOutline() {
    requestAnimationFrame(() => {
      const headings = root?.querySelectorAll<HTMLElement>("article.markdown h1, article.markdown h2, article.markdown h3, article.markdown h4, article.markdown h5, article.markdown h6, .docx-content [data-lightmark-heading-level]");
      onOutline([...(headings ?? [])].map((heading, index) => ({
        level: heading.dataset.lightmarkHeadingLevel
          ? Number(heading.dataset.lightmarkHeadingLevel)
          : Number(heading.tagName.slice(1)),
        title: heading.textContent?.trim().replace(/\s+/g, " ") ?? "",
        index,
      })));
    });
  }

  $effect(() => {
    const currentPath = path;
    const currentGeneration = ++generation;
    kind = getFileType(currentPath);
    content = "";
    docxBytes = null;
    fileSize = 0;
    marks = [];
    loading = true;
    error = "";
    void (async () => {
      try {
        if (kind === "pdf") {
          const info = await invoke<{ fileSize: number }>("get_file_info", { path: currentPath });
          fileSize = info.fileSize;
        } else if (kind === "docx" || kind === "doc") {
          const bytes = kind === "doc" ? await invoke<number[]>("convert_doc_to_docx_optional", { path: currentPath }) : await invoke<number[]>("read_file_bytes", { path: currentPath });
          docxBytes = Uint8Array.from(bytes).buffer;
          kind = "docx";
        } else if (kind === "text" || kind === "markdown" || kind === "code") {
          content = await invoke<string>("read_text_file", { path: currentPath });
        } else {
          throw new Error(language === "zh" ? "暂不支持此文件格式" : "This file format is not supported");
        }
        const sidecar = await readSidecar(currentPath);
        marks = sidecar?.marks ?? [];
        if (currentGeneration === generation) loading = false;
      } catch (cause) {
        if (currentGeneration !== generation) return;
        error = String(cause);
        loading = false;
      }
    })();
  });

  const noop = () => undefined;
</script>

<section class="compare-pane" data-compare-pane={paneId}>
  <header class="compare-pane-header">
    <div class="compare-pane-title" title={path}>{fileName(path)} <span>{kind.toUpperCase()}</span></div>
    <div class="compare-pane-meta">{marks.length} {language === "zh" ? "条标注" : "marks"}</div>
    <button class="compare-pane-close" aria-label={language === "zh" ? "关闭对照文档" : "Close comparison document"} onclick={onClose}>×</button>
  </header>
  <div class="compare-pane-content" bind:this={root}>
    {#if loading}<div class="compare-pane-state">{language === "zh" ? "正在读取文档…" : "Reading document…"}</div>
    {:else if error}<div class="compare-pane-state compare-pane-error">{error}</div>
    {:else if kind === "text"}<TextViewer {content} />
    {:else if kind === "markdown"}<MarkdownViewer {content} onRendered={publishOutline} />
    {:else if kind === "code"}<CodeViewer {content} extension={path.split(".").pop()?.toLowerCase() ?? ""} />
    {:else if kind === "docx" && docxBytes}<DocxViewer data={docxBytes} {language} onRendered={publishOutline} onViewerError={(message) => error = message} />
    {:else if kind === "pdf" && fileSize}<PdfViewer path={path} {fileSize} {marks} activeNoteId={null} {language} fileUnchanged={true} jumpRequest={null} scrollRoot={root!} bind:pageCount bind:zoom bind:regionMode onSelection={noop} onTextSelection={noop} onRegionSelection={noop} onAnchorValidation={noop} onViewerError={(message) => error = message} />
    {/if}
  </div>
</section>

<style>
  .compare-pane { display: flex; min-width: 0; min-height: 0; flex: 1; flex-direction: column; overflow: hidden; border: 1px solid var(--line); border-radius: var(--radius-md); background: var(--surface); }
  .compare-pane-header { display: flex; min-height: 42px; flex: 0 0 42px; align-items: center; gap: 10px; padding: 0 12px; border-bottom: 1px solid var(--line); background: var(--surface-raised); }
  .compare-pane-title { min-width: 0; overflow: hidden; color: var(--text); font-size: var(--fs-sm); font-weight: 650; text-overflow: ellipsis; white-space: nowrap; }
  .compare-pane-title span { margin-left: 5px; color: var(--accent); font-size: 10px; }
  .compare-pane-meta { margin-left: auto; color: var(--muted); font-size: var(--fs-xs); }
  .compare-pane-close { width: 26px; height: 26px; border: 0; border-radius: 5px; background: transparent; color: var(--muted); font-size: 18px; }
  .compare-pane-close:hover { background: var(--panel); color: var(--text); }
  .compare-pane-content { min-height: 0; flex: 1; overflow: auto; background: var(--surface); }
  .compare-pane-state { display: grid; height: 100%; min-height: 140px; place-items: center; padding: 20px; color: var(--muted); font-size: var(--fs-sm); }
  .compare-pane-error { color: var(--danger); }
</style>
