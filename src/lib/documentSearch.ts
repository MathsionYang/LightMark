export type TextMatch = { start: number; end: number };

export function findTextMatches(source: string, query: string): TextMatch[] {
  const term = query.trim();
  if (!source || !term) return [];

  const escaped = term.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const matcher = new RegExp(escaped, "giu");
  return Array.from(source.matchAll(matcher), (match) => {
    const start = match.index ?? 0;
    return { start, end: start + match[0].length };
  });
}
