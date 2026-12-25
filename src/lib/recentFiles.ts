export const RECENT_FILES_KEY = "lightmark.recent-files.v1";
export const MAX_RECENT_FILES = 8;

export function addRecentFile(paths: string[], path: string): string[] {
  const normalized = path.trim();
  if (!normalized) return paths.slice(0, MAX_RECENT_FILES);
  return [normalized, ...paths.filter((entry) => entry.toLowerCase() !== normalized.toLowerCase())]
    .slice(0, MAX_RECENT_FILES);
}

export function parseRecentFiles(value: string | null): string[] {
  if (!value) return [];
  try {
    const parsed: unknown = JSON.parse(value);
    if (!Array.isArray(parsed)) return [];
    return parsed.filter((path): path is string => typeof path === "string" && path.trim().length > 0)
      .slice(0, MAX_RECENT_FILES);
  } catch {
    return [];
  }
}

export function removeRecentFiles(paths: string[], removedPaths: string[]): string[] {
  const removed = new Set(removedPaths.map((path) => path.toLocaleLowerCase()));
  return paths.filter((path) => !removed.has(path.toLocaleLowerCase()));
}
