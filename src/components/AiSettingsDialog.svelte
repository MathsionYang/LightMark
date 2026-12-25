<script lang="ts">
  import { defaultAiConfig, testAiConnection, type AiConfig } from "../lib/ai";
  import type { Language } from "../lib/i18n";

  let { open, language, config, onClose, onSave }: {
    open: boolean;
    language: Language;
    config: AiConfig;
    onClose: () => void;
    onSave: (config: AiConfig) => void;
  } = $props();

  let dialog = $state<HTMLDialogElement | null>(null);
  let draft = $state<AiConfig>({ ...defaultAiConfig });
  let testing = $state(false);
  let status = $state("");
  let statusError = $state(false);

  $effect(() => {
    if (open && dialog && !dialog.open) {
      draft = { ...config };
      status = "";
      statusError = false;
      dialog.showModal();
    }
    if (!open && dialog?.open) dialog.close();
  });

  async function testConnection() {
    testing = true;
    status = "";
    statusError = false;
    try {
      status = language === "zh" ? "连接成功" : await testAiConnection(draft);
      if (language === "zh") await testAiConnection(draft);
    } catch (error) {
      statusError = true;
      status = language === "zh" ? `连接失败：${String(error)}` : `Connection failed: ${String(error)}`;
    } finally {
      testing = false;
    }
  }

  function save() {
    onSave({ ...draft, baseUrl: draft.baseUrl.trim().replace(/\/+$/, "") });
    dialog?.close();
  }
</script>

<dialog class="ai-dialog" bind:this={dialog} onclose={onClose}>
  <header class="ai-dialog-header">
    <div>
      <h2>{language === "zh" ? "AI 审阅配置" : "AI review settings"}</h2>
      <p>{language === "zh" ? "配置 OpenAI 兼容接口，文档只会在你主动发起审阅时发送。" : "Configure an OpenAI-compatible endpoint. Documents are sent only when you start a review."}</p>
    </div>
    <button aria-label={language === "zh" ? "关闭" : "Close"} onclick={() => dialog?.close()}>×</button>
  </header>

  <div class="ai-dialog-content">
    <label class="ai-switch"><input type="checkbox" bind:checked={draft.enabled} /><span>{language === "zh" ? "启用 AI 审阅" : "Enable AI review"}</span></label>
    <label>{language === "zh" ? "服务商" : "Provider"}<input bind:value={draft.provider} placeholder="OpenAI compatible" /></label>
    <label>{language === "zh" ? "API 地址" : "API base URL"}<input bind:value={draft.baseUrl} placeholder="https://api.openai.com/v1" /></label>
    <label>{language === "zh" ? "模型名称" : "Model"}<input bind:value={draft.model} placeholder="gpt-4o-mini" /></label>
    <label>{language === "zh" ? "API Key" : "API key"}<input type="password" bind:value={draft.apiKey} autocomplete="off" placeholder={language === "zh" ? "仅保存在本机" : "Stored locally only"} /></label>
    <div class="ai-number-row">
      <label>{language === "zh" ? "温度" : "Temperature"}<input type="number" min="0" max="2" step="0.1" bind:value={draft.temperature} /></label>
      <label>{language === "zh" ? "最大输出 Token" : "Max output tokens"}<input type="number" min="128" max="32000" step="128" bind:value={draft.maxTokens} /></label>
    </div>
    {#if status}<div class:ai-status-error={statusError} class="ai-status" role="status">{status}</div>{/if}
  </div>

  <footer class="ai-dialog-footer">
    <button onclick={() => void testConnection()} disabled={testing || !draft.baseUrl.trim()}>{testing ? (language === "zh" ? "测试中…" : "Testing…") : (language === "zh" ? "测试连接" : "Test connection")}</button>
    <span></span>
    <button onclick={() => dialog?.close()}>{language === "zh" ? "取消" : "Cancel"}</button>
    <button class="primary" onclick={save}>{language === "zh" ? "保存配置" : "Save settings"}</button>
  </footer>
</dialog>

<style>
  .ai-dialog { width: min(560px, calc(100% - 36px)); padding: 0; border: 1px solid var(--line); border-radius: var(--radius-lg); background: var(--surface-raised); color: var(--text); box-shadow: var(--shadow-md); }
  .ai-dialog::backdrop { background: #10182878; backdrop-filter: blur(2px); }
  .ai-dialog-header { display: flex; align-items: flex-start; justify-content: space-between; gap: 16px; padding: 20px 22px; border-bottom: 1px solid var(--line); }
  .ai-dialog-header h2 { margin: 0; font-size: 17px; }
  .ai-dialog-header p { max-width: 420px; margin: 6px 0 0; color: var(--muted); font-size: var(--fs-xs); line-height: 1.5; }
  .ai-dialog-header > button { width: 30px; height: 30px; border: 0; border-radius: 7px; background: transparent; color: var(--muted); font-size: 22px; }
  .ai-dialog-header > button:hover { background: var(--panel); color: var(--text); }
  .ai-dialog-content { display: grid; gap: 13px; padding: 20px 22px; }
  .ai-dialog-content label { display: grid; gap: 6px; color: var(--text-secondary); font-size: var(--fs-sm); }
  .ai-dialog-content input { min-height: 35px; padding: 7px 9px; border: 1px solid var(--line-strong); border-radius: var(--radius-sm); background: var(--surface); color: var(--text); }
  .ai-switch { display: flex !important; grid-template-columns: none; align-items: center; gap: 8px !important; color: var(--text) !important; }
  .ai-switch input { min-height: auto; accent-color: var(--accent); }
  .ai-number-row { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; }
  .ai-status { padding: 8px 10px; border-radius: var(--radius-sm); background: var(--accent-soft); color: var(--accent); font-size: var(--fs-sm); }
  .ai-status-error { background: color-mix(in srgb, var(--danger) 10%, var(--surface)); color: var(--danger); }
  .ai-dialog-footer { display: flex; align-items: center; gap: 8px; padding: 13px 22px; border-top: 1px solid var(--line); }
  .ai-dialog-footer span { flex: 1; }
  .ai-dialog-footer button { min-height: 34px; padding: 7px 12px; border: 1px solid var(--line-strong); border-radius: var(--radius-sm); background: var(--surface); color: var(--text-secondary); font-size: var(--fs-sm); }
  .ai-dialog-footer button.primary { border-color: var(--accent); background: var(--accent); color: #fff; }
  @media (max-width: 560px) { .ai-number-row { grid-template-columns: 1fr; } }
</style>
