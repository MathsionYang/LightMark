import type { HLJSApi, LanguageFn } from "highlight.js";

type LanguageModule = { default: LanguageFn };
const languageLoaders: Record<string, () => Promise<LanguageModule>> = {
  javascript: () => import("highlight.js/lib/languages/javascript"),
  typescript: () => import("highlight.js/lib/languages/typescript"),
  rust: () => import("highlight.js/lib/languages/rust"),
  python: () => import("highlight.js/lib/languages/python"),
  json: () => import("highlight.js/lib/languages/json"),
  bash: () => import("highlight.js/lib/languages/bash"),
  xml: () => import("highlight.js/lib/languages/xml"),
  css: () => import("highlight.js/lib/languages/css"),
  markdown: () => import("highlight.js/lib/languages/markdown"),
  go: () => import("highlight.js/lib/languages/go"),
  java: () => import("highlight.js/lib/languages/java"),
  cpp: () => import("highlight.js/lib/languages/cpp"),
  yaml: () => import("highlight.js/lib/languages/yaml"),
  toml: () => import("highlight.js/lib/languages/ini"),
  sql: () => import("highlight.js/lib/languages/sql"),
};

const aliases: Record<string, string> = {
  js: "javascript", jsx: "javascript", mjs: "javascript", cjs: "javascript",
  ts: "typescript", tsx: "typescript", mts: "typescript", cts: "typescript",
  rs: "rust", py: "python", h: "cpp", c: "cpp", cc: "cpp", hpp: "cpp", html: "xml", htm: "xml",
  sh: "bash", shell: "bash", yml: "yaml", md: "markdown", markdown: "markdown", toml: "toml",
};

let highlighter: Promise<HLJSApi> | undefined;
let highlighterApi: HLJSApi | undefined;
const registered = new Set<string>();

async function getHighlighter(): Promise<HLJSApi> {
  highlighter ??= import("highlight.js/lib/core").then(({ default: core }) => (highlighterApi = core));
  return highlighter;
}

export async function prepareLanguages(names: string[]): Promise<void> {
  const normalized = [...new Set(names.map((name) => aliases[name.toLowerCase()] ?? name.toLowerCase()))];
  const core = await getHighlighter();
  await Promise.all(normalized.map(async (name) => {
    if (registered.has(name) || !languageLoaders[name]) return;
    const module = await languageLoaders[name]();
    core.registerLanguage(name, module.default);
    registered.add(name);
  }));
}

export function languageForExtension(extension: string): string {
  const lower = extension.toLowerCase();
  return aliases[lower] ?? ({ go: "go", java: "java", json: "json", css: "css", yaml: "yaml", toml: "toml" }[lower] ?? "plaintext");
}

export async function highlightCode(code: string, language: string): Promise<string> {
  await prepareLanguages([language]);
  const core = await getHighlighter();
  const normalized = aliases[language.toLowerCase()] ?? language.toLowerCase();
  return languageLoaders[normalized] ? core.highlight(code, { language: normalized }).value : escapeHtml(code);
}

export async function highlightPrepared(code: string, language: string): Promise<string> {
  await getHighlighter();
  return highlightPreparedSync(code, language);
}

export function highlightPreparedSync(code: string, language: string): string {
  const normalized = aliases[language.toLowerCase()] ?? language.toLowerCase();
  // Called only after prepareLanguages has initialized the core and registered languages.
  return highlighterApi && registered.has(normalized) ? highlighterApi.highlight(code, { language: normalized }).value : escapeHtml(code);
}

export function escapeHtml(value: string): string {
  return value.replace(/[&<>"']/g, (char) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[char]!);
}
