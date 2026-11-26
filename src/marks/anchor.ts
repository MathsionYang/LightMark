import type { Mark } from "./types";

export type TextAnchor = {
  start: number;
  end: number;
  prefix: string;
  suffix: string;
  textQuote: string;
  textHash: string;
};

export type ResolvedAnchor = { start: number; end: number; orphan: boolean };

const CONTEXT_LENGTH = 32;

export async function createTextAnchor(source: string, start: number, end: number): Promise<TextAnchor> {
  if (!Number.isInteger(start) || !Number.isInteger(end) || start < 0 || end <= start || end > source.length) {
    throw new RangeError("Selection is outside the source text.");
  }
  const textQuote = source.slice(start, end);
  return {
    start,
    end,
    prefix: source.slice(Math.max(0, start - CONTEXT_LENGTH), start),
    suffix: source.slice(end, end + CONTEXT_LENGTH),
    textQuote,
    textHash: await hashText(textQuote),
  };
}

export async function resolveTextAnchor(source: string, anchor: TextAnchor): Promise<ResolvedAnchor> {
  if (!anchor.textQuote || await hashText(anchor.textQuote) !== anchor.textHash) {
    return { start: anchor.start, end: anchor.end, orphan: true };
  }
  const original = source.slice(anchor.start, anchor.end);
  if (original === anchor.textQuote && await hashText(original) === anchor.textHash) {
    return { start: anchor.start, end: anchor.end, orphan: false };
  }

  const matches: number[] = [];
  for (let at = source.indexOf(anchor.textQuote); at !== -1; at = source.indexOf(anchor.textQuote, at + 1)) matches.push(at);
  if (matches.length === 1) return { start: matches[0], end: matches[0] + anchor.textQuote.length, orphan: false };

  const contextual = matches.filter((at) => {
    const before = source.slice(Math.max(0, at - anchor.prefix.length), at);
    const after = source.slice(at + anchor.textQuote.length, at + anchor.textQuote.length + anchor.suffix.length);
    return before === anchor.prefix && after === anchor.suffix;
  });
  if (contextual.length === 1) return { start: contextual[0], end: contextual[0] + anchor.textQuote.length, orphan: false };
  return { start: anchor.start, end: anchor.end, orphan: true };
}

export function uniqueMarkdownRange(source: string, quote: string): { start: number; end: number } | null {
  if (!quote) return null;
  const start = source.indexOf(quote);
  if (start === -1 || source.indexOf(quote, start + 1) !== -1) return null;
  return { start, end: start + quote.length };
}

export function uniqueSourceRange(source: string, quote: string): { start: number; end: number } | null {
  if (!quote) return null;
  const start = source.indexOf(quote);
  if (start === -1 || source.indexOf(quote, start + 1) !== -1) return null;
  return { start, end: start + quote.length };
}

export function selectionOffsets(root: HTMLElement, source: string): { start: number; end: number; quote: string } | null {
  const selection = window.getSelection();
  if (!selection || selection.isCollapsed || selection.rangeCount === 0) return null;
  const range = selection.getRangeAt(0);
  if (!root.contains(range.startContainer) || !root.contains(range.endContainer)) return null;
  const before = document.createRange();
  before.selectNodeContents(root);
  before.setEnd(range.startContainer, range.startOffset);
  const quote = range.toString();
  const start = before.toString().length;
  if (!quote) return null;
  if (source.slice(start, start + quote.length) === quote) return { start, end: start + quote.length, quote };
  const mapped = uniqueSourceRange(source, quote);
  return mapped ? { ...mapped, quote } : null;
}

export function selectedQuote(root: HTMLElement): string {
  const selection = window.getSelection();
  if (!selection || selection.isCollapsed || selection.rangeCount === 0) return "";
  const range = selection.getRangeAt(0);
  if (!root.contains(range.startContainer) || !root.contains(range.endContainer)) return "";
  return range.toString();
}

export function markdownSelectionOffsets(root: HTMLElement, source: string): { start: number; end: number; quote: string } | null {
  const selection = window.getSelection();
  if (!selection || selection.isCollapsed || selection.rangeCount === 0) return null;
  const range = selection.getRangeAt(0);
  if (!root.contains(range.startContainer) || !root.contains(range.endContainer)) return null;
  const quote = range.toString();
  const mapped = uniqueMarkdownRange(source, quote) ?? uniqueSourceRange(source, quote);
  return mapped ? { ...mapped, quote } : null;
}

export function decorateTextRanges(root: HTMLElement, marks: Mark[], ranges: Map<string, ResolvedAnchor>, activeNoteId: string | null = null): void {
  const textSurface = root.querySelector<HTMLElement>("article.markdown, pre.code > code, pre.plain-text, .docx-content");
  if (!textSurface) return;
  root = textSurface;
  for (const existing of root.querySelectorAll<HTMLElement>("[data-lightmark-id]")) {
    const parent = existing.parentNode;
    if (!parent) continue;
    while (existing.firstChild) parent.insertBefore(existing.firstChild, existing);
    parent.removeChild(existing);
  }
  root.normalize();

  const decorations = marks
    .filter((mark) => !mark.orphan && ranges.has(mark.id))
    .map((mark) => ({ mark, range: ranges.get(mark.id)! }))
    .sort((a, b) => b.range.start - a.range.start);

  for (const { mark, range } of decorations) {
    const domRange = rangeForOffsets(root, range.start, range.end);
    if (!domRange || domRange.collapsed) continue;
    const wrapper = document.createElement("mark");
    wrapper.dataset.lightmarkId = mark.id;
    wrapper.dataset.lightmarkType = mark.type;
    wrapper.dataset.activeNote = String(mark.id === activeNoteId);
    wrapper.style.setProperty("--mark-color", mark.color);
    if (mark.type === "highlight") wrapper.style.backgroundColor = mark.color;
    wrapper.style.borderRadius = "2px";
    wrapper.style.color = "inherit";
    wrapper.append(domRange.extractContents());
    domRange.insertNode(wrapper);
  }
}

export function rangeForOffsets(root: HTMLElement, start: number, end: number): Range | null {
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  let node = walker.nextNode() as Text | null;
  let offset = 0;
  let startNode: Text | null = null;
  let startOffset = 0;
  let endNode: Text | null = null;
  let endOffset = 0;

  while (node) {
    const nextOffset = offset + node.length;
    if (!startNode && start >= offset && start <= nextOffset) {
      startNode = node;
      startOffset = start - offset;
    }
    if (end >= offset && end <= nextOffset) {
      endNode = node;
      endOffset = end - offset;
      break;
    }
    offset = nextOffset;
    node = walker.nextNode() as Text | null;
  }
  if (!startNode || !endNode) return null;
  const range = document.createRange();
  range.setStart(startNode, startOffset);
  range.setEnd(endNode, endOffset);
  return range;
}

export function resolveMarkdownDomRange(root: HTMLElement, quote: string): { start: number; end: number } | null {
  if (!quote) return null;
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  const nodes: Text[] = [];
  let text = "";
  let node = walker.nextNode() as Text | null;
  while (node) {
    nodes.push(node);
    text += node.data;
    node = walker.nextNode() as Text | null;
  }
  const start = text.indexOf(quote);
  if (start === -1 || text.indexOf(quote, start + 1) !== -1) return null;
  return { start, end: start + quote.length };
}

export function markdownQuoteRange(root: HTMLElement, quote: string): { start: number; end: number } | null {
  return resolveMarkdownDomRange(root, quote);
}

async function hashText(text: string): Promise<string> {
  const digest = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text));
  return `sha256:${Array.from(new Uint8Array(digest), (byte) => byte.toString(16).padStart(2, "0")).join("")}`;
}
