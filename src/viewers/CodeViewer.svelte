<script lang="ts">
  import { onMount } from "svelte";
  import { highlightCode, languageForExtension } from "../lib/highlight";

  let { content, extension, onRendered }: { content: string; extension: string; onRendered?: () => void } = $props();
  let highlighted = $state("");
  let failed = $state(false);
  function escape(value: string) {
    return value.replace(/[&<>"']/g, (char) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[char]!);
  }

  $effect(() => {
    const source = content;
    const language = languageForExtension(extension);
    failed = false;
    void highlightCode(source, language).then((html) => { highlighted = html; onRendered?.(); }).catch(() => { failed = true; onRendered?.(); });
  });
</script>

<pre class="code"><code class:raw={failed}>{@html failed ? escape(content) : highlighted}</code></pre>

<style>
  .code { margin: 0; padding: 28px 34px; color: var(--text); font: 14px/1.7 ui-monospace, SFMono-Regular, Consolas, monospace; white-space: pre; overflow: auto; tab-size: 2; }
  .code :global(.hljs-keyword), .code :global(.hljs-literal) { color: #c792ea; }
  .code :global(.hljs-string), .code :global(.hljs-attr) { color: #c3e88d; }
  .code :global(.hljs-comment) { color: #718096; }
  .code :global(.hljs-title), .code :global(.hljs-function) { color: #82aaff; }
  :global([data-theme="dark"]) .code { color: var(--text); }
</style>
