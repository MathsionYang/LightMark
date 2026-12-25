export type AiConfig = {
  enabled: boolean;
  provider: string;
  baseUrl: string;
  model: string;
  apiKey: string;
  temperature: number;
  maxTokens: number;
};

export type AiReviewDraft = { quote: string; note: string };

export const AI_CONFIG_KEY = "lightmark.ai.config";

export const defaultAiConfig: AiConfig = {
  enabled: false,
  provider: "OpenAI compatible",
  baseUrl: "https://api.openai.com/v1",
  model: "gpt-4o-mini",
  apiKey: "",
  temperature: 0.2,
  maxTokens: 1200,
};

export function readAiConfig(): AiConfig {
  try {
    const parsed = JSON.parse(localStorage.getItem(AI_CONFIG_KEY) ?? "null") as Partial<AiConfig> | null;
    return {
      ...defaultAiConfig,
      ...parsed,
      temperature: Number.isFinite(parsed?.temperature) ? Number(parsed?.temperature) : defaultAiConfig.temperature,
      maxTokens: Number.isFinite(parsed?.maxTokens) ? Number(parsed?.maxTokens) : defaultAiConfig.maxTokens,
    };
  } catch {
    return { ...defaultAiConfig };
  }
}

export function writeAiConfig(config: AiConfig): void {
  localStorage.setItem(AI_CONFIG_KEY, JSON.stringify(config));
}

export async function testAiConnection(config: AiConfig): Promise<string> {
  const baseUrl = config.baseUrl.trim().replace(/\/+$/, "");
  if (!baseUrl) throw new Error("Base URL is required.");
  const response = await fetch(`${baseUrl}/models`, {
    headers: config.apiKey.trim() ? { Authorization: `Bearer ${config.apiKey.trim()}` } : {},
  });
  if (!response.ok) throw new Error(`HTTP ${response.status}`);
  return "Connection succeeded.";
}

export async function generateAiReviewDrafts(config: AiConfig, documentText: string, language: "zh" | "en"): Promise<AiReviewDraft[]> {
  const baseUrl = config.baseUrl.trim().replace(/\/+$/, "");
  if (!baseUrl || !config.model.trim()) throw new Error(language === "zh" ? "请先填写 API 地址和模型名称。" : "Enter an API URL and model first.");
  if (!config.apiKey.trim()) throw new Error(language === "zh" ? "请先填写 API Key。" : "Enter an API key first.");
  const instruction = language === "zh"
    ? "请审阅下面的文档内容，找出最多 10 个明确、可操作的问题。只返回 JSON 数组，每项包含 quote 和 note。quote 必须是文档中的连续原文，note 是简洁的中文批注。如果没有问题，返回空数组。"
    : "Review the document below and find up to 10 concrete, actionable issues. Return only a JSON array with quote and note fields. quote must be an exact contiguous excerpt from the document and note must be concise English. Return [] when there are no issues.";
  const response = await fetch(`${baseUrl}/chat/completions`, {
    method: "POST",
    headers: { "Content-Type": "application/json", Authorization: `Bearer ${config.apiKey.trim()}` },
    body: JSON.stringify({
      model: config.model.trim(),
      temperature: config.temperature,
      max_tokens: config.maxTokens,
      messages: [
        { role: "system", content: instruction },
        { role: "user", content: documentText.slice(0, 30000) },
      ],
    }),
  });
  if (!response.ok) throw new Error(`HTTP ${response.status}`);
  const payload = await response.json() as { choices?: Array<{ message?: { content?: string } }> };
  const content = payload.choices?.[0]?.message?.content?.trim() ?? "";
  const normalized = content.replace(/^```(?:json)?\s*/i, "").replace(/\s*```$/, "");
  const parsed = JSON.parse(normalized) as { drafts?: unknown[] } | unknown[];
  const items = Array.isArray(parsed) ? parsed : parsed && typeof parsed === "object" && Array.isArray(parsed.drafts) ? parsed.drafts : [];
  return items
    .filter((item): item is { quote: string; note: string } => Boolean(item && typeof item === "object" && typeof (item as { quote?: unknown }).quote === "string" && typeof (item as { note?: unknown }).note === "string"))
    .map((item) => ({ quote: item.quote.trim(), note: item.note.trim() }))
    .filter((item) => item.quote && item.note)
    .slice(0, 10);
}
