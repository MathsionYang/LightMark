<script lang="ts">
  import { tick } from "svelte";
  import { translate, type Language } from "../lib/i18n";

  let {
    data,
    language = "zh",
    onRendered,
    onViewerError,
  }: {
    data: ArrayBuffer;
    language?: Language;
    onRendered: (text: string) => void;
    onViewerError: (message: string) => void;
  } = $props();

  let root = $state<HTMLElement | null>(null);
  let styleRoot = $state<HTMLElement | null>(null);
  let loading = $state(true);

  $effect(() => {
    const source = data;
    const contentRoot = root;
    const stylesRoot = styleRoot;
    if (!contentRoot || !stylesRoot) return;

    let cancelled = false;
    loading = true;

    void (async () => {
      try {
        const { renderAsync } = await import("docx-preview");
        await renderAsync(source, contentRoot, stylesRoot, {
          className: "lightmark-docx",
          ignoreLastRenderedPageBreak: false,
          renderAltChunks: false,
          useBase64URL: true,
        });
        if (cancelled) return;

        markHeadingParagraphs(contentRoot);
        await tick();
        if (!cancelled) onRendered(contentRoot.textContent ?? "");
      } catch (error) {
        if (!cancelled) {
          onViewerError(language === "zh" ? `DOCX 预览失败：${String(error)}` : `DOCX preview failed: ${String(error)}`);
        }
      } finally {
        if (!cancelled) loading = false;
      }
    })();

    return () => { cancelled = true; };
  });

  function markHeadingParagraphs(contentRoot: HTMLElement) {
    for (const paragraph of contentRoot.querySelectorAll<HTMLParagraphElement>("p")) {
      const level = headingLevelFromClasses(paragraph.classList);
      if (level) paragraph.dataset.lightmarkHeadingLevel = String(level);
    }
  }

  function headingLevelFromClasses(classNames: DOMTokenList): number | null {
    for (const className of classNames) {
      const styleName = className.replace(/^lightmark-docx_/, "");
      const heading = /^(?:heading|标题)-?([1-6])$/i.exec(styleName);
      if (heading) return Number(heading[1]);
    }
    return null;
  }
</script>

{#if loading}
  <div class="docx-loading">{translate(language, "docxOpening")}</div>
{/if}
<div class="docx-style-container" bind:this={styleRoot} aria-hidden="true"></div>
<article class="docx-content" bind:this={root} class:loading></article>

<style>
  .docx-content { min-height: 100%; color: var(--text); background: #e7e9ee; font-family: "Segoe UI", "Microsoft YaHei", sans-serif; overflow-wrap: anywhere; }
  .docx-content :global(.lightmark-docx-wrapper) { min-height: 100%; padding: 30px 24px; background: #e7e9ee; }
  .docx-content :global(img) { max-width: 100%; }
  .docx-style-container { display: none; }
  .docx-loading { position: sticky; top: 0; z-index: 2; padding: 8px 16px; background: var(--surface); color: var(--muted); font-size: 12px; }
  :global([data-theme="dark"]) .docx-content,
  :global([data-theme="dark"]) .docx-content :global(.lightmark-docx-wrapper) { background: #25282e; }
  @media (max-width: 1000px) {
    .docx-content :global(.lightmark-docx-wrapper) { padding: 16px 8px; }
  }
</style>
