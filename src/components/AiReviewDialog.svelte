<script lang="ts">
  import { generateAiReviewDrafts, type AiConfig, type AiReviewDraft } from "../lib/ai";
  import type { Language } from "../lib/i18n";

  let { open, language, config, documentText, onClose, onApply }: {
    open: boolean;
    language: Language;
    config: AiConfig;
    documentText: string;
    onClose: () => void;
    onApply: (drafts: AiReviewDraft[]) => void;
  } = $props();

  let dialog = $state<HTMLDialogElement | null>(null);
  let drafts = $state<AiReviewDraft[]>([]);
  let selected = $state<boolean[]>([]);
  let busy = $state(false);
  let error = $state("");

  $effect(() => {
    if (open && dialog && !dialog.open) {
      drafts = [];
      selected = [];
      error = "";
      dialog.showModal();
    }
    if (!open && dialog?.open) dialog.close();
  });

  async function runReview() {
    busy = true;
    error = "";
    try {
      drafts = await generateAiReviewDrafts(config, documentText, language);
      selected = drafts.map(() => true);
    } catch (cause) {
      error = language === "zh" ? `AI 审阅失败：${String(cause)}` : `AI review failed: ${String(cause)}`;
    } finally {
      busy = false;
    }
  }

  function applySelected() {
    onApply(drafts.filter((_, index) => selected[index]));
    dialog?.close();
  }
</script>

<dialog class="ai-review-dialog" bind:this={dialog} onclose={onClose}>
  <header class="ai-review-header">
    <div>
      <h2>{language === "zh" ? "AI 文档审阅" : "AI document review"}</h2>
      <p>{language === "zh" ? `当前文档 ${documentText.length.toLocaleString()} 字符，结果需要确认后才会写入批注。` : `${documentText.length.toLocaleString()} characters. Results are written as notes only after confirmation.`}</p>
    </div>
    <button aria-label={language === "zh" ? "关闭" : "Close"} onclick={() => dialog?.close()}>×</button>
  </header>
  <div class="ai-review-content">
    {#if !config.enabled || !config.apiKey.trim()}
      <div class="ai-review-empty">{language === "zh" ? "请先在 AI 配置中启用功能并填写 API Key。" : "Enable AI and add an API key in AI settings first."}</div>
    {:else if !drafts.length && !busy}
      <div class="ai-review-empty">{language === "zh" ? "点击开始审阅，AI 会生成可确认的批注草稿。" : "Start a review to generate note drafts you can confirm."}</div>
    {:else if busy}
      <div class="ai-review-empty">{language === "zh" ? "正在生成审阅草稿…" : "Generating review drafts…"}</div>
    {:else}
      <div class="ai-review-list">
        {#each drafts as draft, index (draft.quote + index)}
          <label class="ai-review-item">
            <input type="checkbox" bind:checked={selected[index]} />
            <div><strong>{draft.quote}</strong><p>{draft.note}</p></div>
          </label>
        {/each}
      </div>
    {/if}
    {#if error}<div class="ai-review-error" role="alert">{error}</div>{/if}
  </div>
  <footer class="ai-review-footer">
    <button onclick={() => dialog?.close()}>{language === "zh" ? "取消" : "Cancel"}</button>
    <span></span>
    {#if drafts.length}<button class="primary" disabled={!selected.some(Boolean)} onclick={applySelected}>{language === "zh" ? "写入选中批注" : "Add selected notes"}</button>{/if}
    <button class="primary" disabled={busy || !config.enabled || !config.apiKey.trim() || !documentText.trim()} onclick={() => void runReview()}>{busy ? (language === "zh" ? "审阅中…" : "Reviewing…") : (language === "zh" ? "开始审阅" : "Start review")}</button>
  </footer>
</dialog>

<style>
  .ai-review-dialog { width: min(700px, calc(100% - 36px)); max-height: 84vh; padding: 0; border: 1px solid var(--line); border-radius: var(--radius-lg); background: var(--surface-raised); color: var(--text); box-shadow: var(--shadow-md); }
  .ai-review-dialog::backdrop { background: #10182878; backdrop-filter: blur(2px); }
  .ai-review-header { display: flex; justify-content: space-between; gap: 16px; padding: 20px 22px; border-bottom: 1px solid var(--line); }
  .ai-review-header h2 { margin: 0; font-size: 17px; }
  .ai-review-header p { margin: 6px 0 0; color: var(--muted); font-size: var(--fs-xs); }
  .ai-review-header > button { width: 30px; height: 30px; border: 0; border-radius: 7px; background: transparent; color: var(--muted); font-size: 22px; }
  .ai-review-content { min-height: 240px; max-height: 58vh; padding: 18px 22px; overflow: auto; }
  .ai-review-empty { display: grid; min-height: 210px; place-items: center; color: var(--muted); font-size: var(--fs-sm); text-align: center; }
  .ai-review-list { display: grid; gap: 10px; }
  .ai-review-item { display: flex; gap: 10px; padding: 12px; border: 1px solid var(--line); border-radius: var(--radius-md); background: var(--surface); cursor: pointer; }
  .ai-review-item input { margin-top: 4px; accent-color: var(--accent); }
  .ai-review-item strong { color: var(--text); font-size: var(--fs-sm); }
  .ai-review-item p { margin: 6px 0 0; color: var(--text-secondary); font-size: var(--fs-sm); line-height: 1.5; }
  .ai-review-error { margin-top: 12px; padding: 9px 10px; border-radius: var(--radius-sm); background: color-mix(in srgb, var(--danger) 10%, var(--surface)); color: var(--danger); font-size: var(--fs-sm); }
  .ai-review-footer { display: flex; gap: 8px; padding: 13px 22px; border-top: 1px solid var(--line); }
  .ai-review-footer span { flex: 1; }
  .ai-review-footer button { min-height: 34px; padding: 7px 12px; border: 1px solid var(--line-strong); border-radius: var(--radius-sm); background: var(--surface); color: var(--text-secondary); font-size: var(--fs-sm); }
  .ai-review-footer .primary { border-color: var(--accent); background: var(--accent); color: #fff; }
</style>
