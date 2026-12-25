<script lang="ts">
  import { escapeHtml, highlightPreparedSync, prepareLanguages } from "../lib/highlight";

  let { content, onRendered }: { content: string; onRendered?: () => void } = $props();
  let rendered = $state("");
  let failed = $state(false);

  $effect(() => {
    const source = content;
    failed = false;
    void renderMarkdown(source).then((html) => { rendered = html; onRendered?.(); }).catch(() => { failed = true; onRendered?.(); });
  });

  async function renderMarkdown(source: string): Promise<string> {
    const languages = [...source.matchAll(/^```\s*([\w+-]+)/gm)].map((match) => match[1]);
    await prepareLanguages(languages);
    const { Marked } = await import("marked");
    const renderer = new Marked({ gfm: true, renderer: {
      html({ text }) { return escapeHtml(text); },
      link({ href, title, text }) {
        if (!/^(https?:|mailto:|\/|#)/i.test(href)) return text;
        const safeHref = escapeHtml(href);
        const safeTitle = title ? ` title="${escapeHtml(title)}"` : "";
        return `<a href="${safeHref}"${safeTitle} rel="noreferrer">${text}</a>`;
      },
      image({ text }) { return escapeHtml(text); },
      code({ text, lang }) {
        const language = lang?.split(/[ ,]/)[0] || "";
        const highlighted = language ? highlightPreparedSync(text, language) : escapeHtml(text);
        return `<pre><code>${highlighted}</code></pre>`;
      },
    }});
    return String(await renderer.parse(source));
  }
</script>

{#if failed}
  <pre class="plain-text">{content}</pre>
{:else}
  <article class="markdown">{@html rendered}</article>
{/if}

<style>
  .markdown { max-width: 900px; margin: 0 auto; padding: 28px 38px 64px; color: var(--text); line-height: 1.75; overflow-wrap: anywhere; }
  .markdown :global(h1), .markdown :global(h2), .markdown :global(h3) { line-height: 1.25; margin-top: 1.5em; }
  .markdown :global(a) { color: var(--accent); }
  .markdown :global(pre) { overflow: auto; padding: 16px; border: 1px solid var(--line); border-radius: 8px; background: var(--panel); }
  .markdown :global(code) { font-family: ui-monospace, SFMono-Regular, Consolas, monospace; }
  .markdown :global(blockquote) { margin-left: 0; padding-left: 16px; border-left: 3px solid var(--line); color: var(--muted); }
  .markdown :global(img) { max-width: 100%; }
  .plain-text { padding: 24px; white-space: pre-wrap; }
  :global([data-theme="dark"]) .markdown { color: var(--text); }
  :global([data-theme="dark"]) .markdown :global(pre) { background: var(--panel); border-color: var(--line); }
  :global([data-theme="dark"]) .markdown :global(blockquote) { color: var(--muted); }
  :global([data-theme="dark"]) .plain-text { color: var(--text); }
</style>
