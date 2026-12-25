export type DocxAnchor = {
  textQuote: string;
  prefix: string;
  suffix: string;
};

export type DocxResolvedAnchor = { start: number; end: number; orphan: boolean };

const CONTEXT_LENGTH = 32;

export function createDocxAnchor(source: string, start: number, end: number): DocxAnchor {
  if (!Number.isInteger(start) || !Number.isInteger(end) || start < 0 || end <= start || end > source.length) {
    throw new RangeError("Selection is outside the DOCX text.");
  }
  return {
    textQuote: source.slice(start, end),
    prefix: source.slice(Math.max(0, start - CONTEXT_LENGTH), start),
    suffix: source.slice(end, end + CONTEXT_LENGTH),
  };
}

export function resolveDocxAnchor(source: string, anchor: DocxAnchor): DocxResolvedAnchor {
  const orphan = { start: -1, end: -1, orphan: true };
  if (!anchor.textQuote) return orphan;

  const matches: number[] = [];
  for (let at = source.indexOf(anchor.textQuote); at !== -1; at = source.indexOf(anchor.textQuote, at + 1)) matches.push(at);
  const candidates = matches.filter((at) =>
    source.slice(Math.max(0, at - anchor.prefix.length), at) === anchor.prefix &&
    source.slice(at + anchor.textQuote.length, at + anchor.textQuote.length + anchor.suffix.length) === anchor.suffix,
  );
  if (candidates.length === 0 && matches.length === 1) {
    return { start: matches[0], end: matches[0] + anchor.textQuote.length, orphan: false };
  }
  if (candidates.length !== 1) return orphan;
  return { start: candidates[0], end: candidates[0] + anchor.textQuote.length, orphan: false };
}
