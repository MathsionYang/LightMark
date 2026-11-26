export type ViewerKind = "text" | "markdown" | "code" | "pdf" | "docx" | "doc" | "unsupported";

const codeExtensions = new Set([
  "js", "mjs", "cjs", "ts", "mts", "cts", "tsx", "jsx", "rs", "py", "go",
  "java", "c", "h", "cc", "cpp", "hpp", "html", "htm", "css", "scss", "json",
  "yaml", "yml", "toml", "sh", "bash", "sql", "xml", "vue", "svelte",
]);

export function getFileType(filePath: string): ViewerKind {
  const extension = filePath.split(/[\\/]/).pop()?.split(".").pop()?.toLowerCase();
  if (!extension || extension === filePath.split(/[\\/]/).pop()?.toLowerCase()) return "unsupported";
  if (extension === "txt") return "text";
  if (extension === "md" || extension === "markdown") return "markdown";
  if (extension === "pdf") return "pdf";
  if (extension === "docx") return "docx";
  if (extension === "doc") return "doc";
  return codeExtensions.has(extension) ? "code" : "unsupported";
}

export function fileName(filePath: string): string {
  return filePath.split(/[\\/]/).pop() || filePath;
}
