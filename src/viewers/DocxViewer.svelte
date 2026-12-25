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
  let html = $state("");
  let loading = $state(true);

  $effect(() => {
    const source = data;
    let cancelled = false;
    loading = true;
    html = "";

    void (async () => {
      try {
        const mammoth = (await import("mammoth/mammoth.browser.js")).default;
        const result = await mammoth.convertToHtml({ arrayBuffer: source }, {
          styleMap: [
            "p[style-name='Heading 1'] => h1:fresh",
            "p[style-name='Heading 2'] => h2:fresh",
            "p[style-name='Heading 3'] => h3:fresh",
            "p[style-name='标题 1'] => h1:fresh",
            "p[style-name='标题 2'] => h2:fresh",
            "p[style-name='标题 3'] => h3:fresh",
            "p[style-name='标题1'] => h1:fresh",
            "p[style-name='标题2'] => h2:fresh",
            "p[style-name='标题3'] => h3:fresh",
          ],
          convertImage: mammoth.images.dataUri,
        });
        if (cancelled) return;
        html = sanitizeMammothHtml(result.value);
        await tick();
        if (!cancelled) onRendered(root?.textContent ?? "");
      } catch (error) {
        if (!cancelled) onViewerError(language === "zh" ? `DOCX 预览失败：${String(error)}` : `DOCX preview failed: ${String(error)}`);
      } finally {
        if (!cancelled) loading = false;
      }
    })();

    return () => { cancelled = true; };
  });

  function sanitizeMammothHtml(fragment: string): string {
    const document = new DOMParser().parseFromString(`<body>${fragment}</body>`, "text/html");
    const allowed = new Set([
      "A", "B", "BLOCKQUOTE", "BR", "CAPTION", "CODE", "DEL", "EM", "H1", "H2", "H3", "H4", "H5", "H6",
      "HR", "I", "IMG", "LI", "OL", "P", "S", "SPAN", "STRONG", "SUB", "SUP", "TABLE", "TBODY", "TD", "TH",
      "THEAD", "TR", "U", "UL",
    ]);
    const elements = Array.from(document.body.querySelectorAll("*"));
    for (const element of elements) {
      if (!allowed.has(element.tagName)) {
        element.replaceWith(...Array.from(element.childNodes));
        continue;
      }
      for (const attribute of Array.from(element.attributes)) {
        if (element.tagName === "A" && attribute.name === "href") {
          try {
            const protocol = new URL(attribute.value, window.location.href).protocol;
            if (["https:", "http:", "mailto:"].includes(protocol)) continue;
          } catch { /* Remove malformed links. */ }
        }
        if (element.tagName === "IMG" && attribute.name === "src" && /^data:image\/[a-z0-9.+-]+;base64,/i.test(attribute.value)) continue;
        if ((element.tagName === "IMG" && attribute.name === "alt") ||
          ((element.tagName === "TD" || element.tagName === "TH") && ["colspan", "rowspan"].includes(attribute.name))) continue;
        element.removeAttribute(attribute.name);
      }
    }
    return document.body.innerHTML;
  }
</script>

{#if loading}
  <div class="docx-loading">{translate(language, "docxOpening")}</div>
{/if}
<article class="docx-content" bind:this={root} class:loading>{@html html}</article>

<style>
  .docx-content { max-width: 900px; margin: 0 auto; padding: 34px 48px 64px; color: var(--text); font-family: "Segoe UI", "Microsoft YaHei", sans-serif; font-size: 14px; line-height: 1.75; overflow-wrap: anywhere; }
  .docx-content :global(h1), .docx-content :global(h2), .docx-content :global(h3), .docx-content :global(h4), .docx-content :global(h5), .docx-content :global(h6) { margin: 1.2em 0 .55em; line-height: 1.35; }
  .docx-content :global(p) { margin: .55em 0; }
  .docx-content :global(ul), .docx-content :global(ol) { padding-left: 1.7em; }
  .docx-content :global(table) { width: 100%; border-collapse: collapse; margin: 1em 0; }
  .docx-content :global(td), .docx-content :global(th) { border: 1px solid var(--line); padding: 6px 9px; vertical-align: top; }
  .docx-content :global(th) { background: var(--panel); font-weight: 600; }
  .docx-content :global(img) { max-width: 100%; height: auto; }
  .docx-content :global(blockquote) { margin: .8em 0; padding-left: 1em; border-left: 3px solid var(--line); color: var(--muted); }
  .docx-content :global(a) { color: #4266d4; }
  .docx-loading { position: sticky; top: 0; z-index: 2; padding: 8px 16px; background: var(--surface); color: var(--muted); font-size: 12px; }
  :global([data-theme="dark"]) .docx-content { color: var(--text); }
  :global([data-theme="dark"]) .docx-content :global(td), :global([data-theme="dark"]) .docx-content :global(th) { border-color: var(--line); }
  :global([data-theme="dark"]) .docx-content :global(th) { background: var(--panel); }
  :global([data-theme="dark"]) .docx-content :global(blockquote) { color: var(--muted); }
  @media (max-width: 1000px) { .docx-content { padding: 24px; } }
</style>
