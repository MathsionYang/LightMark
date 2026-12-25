export type AiConfig = {
  enabled: boolean;
  provider: string;
  baseUrl: string;
  model: string;
  apiKey: string;
  temperature: number;
  maxTokens: number;
};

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
