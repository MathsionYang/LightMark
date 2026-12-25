<script lang="ts">
  let { content }: { content: string } = $props();
</script>

<pre class="plain-text">{content}</pre>

<style>
  .plain-text { margin: 0; padding: 28px 34px; color: var(--text); font: 14px/1.7 ui-monospace, SFMono-Regular, Consolas, monospace; white-space: pre-wrap; overflow-wrap: anywhere; }
  :global([data-theme="dark"]) .plain-text { color: var(--text); }
</style>
