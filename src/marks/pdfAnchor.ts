import type { Mark, PdfAnchor, PdfRect } from "./types";

export type ViewportLike = {
  convertToPdfPoint(x: number, y: number): number[];
  convertToViewportPoint?(x: number, y: number): number[];
};

export function pageHasSelectableText(pageText: string | null | undefined): boolean {
  return !!pageText?.trim();
}

export function rectToPdfCoordinates(
  viewport: ViewportLike,
  pageBounds: { left: number; top: number },
  rect: { left: number; top: number; right: number; bottom: number },
): PdfRect {
  const first = viewport.convertToPdfPoint(rect.left - pageBounds.left, rect.top - pageBounds.top);
  const second = viewport.convertToPdfPoint(rect.right - pageBounds.left, rect.bottom - pageBounds.top);
  const x = Math.min(first[0], second[0]);
  const y = Math.min(first[1], second[1]);
  return { x, y, width: Math.abs(second[0] - first[0]), height: Math.abs(second[1] - first[1]) };
}

export function pdfRectToViewportCoordinates(viewport: ViewportLike, rect: PdfRect): PdfRect | null {
  if (!viewport.convertToViewportPoint) return null;
  const first = viewport.convertToViewportPoint(rect.x, rect.y);
  const second = viewport.convertToViewportPoint(rect.x + rect.width, rect.y + rect.height);
  const x = Math.min(first[0], second[0]);
  const y = Math.min(first[1], second[1]);
  return { x, y, width: Math.abs(second[0] - first[0]), height: Math.abs(second[1] - first[1]) };
}

export function createPdfAnchor(
  page: number,
  rects: PdfRect[],
  textQuote: string,
  pageText: string,
  selectionStart?: number,
): PdfAnchor {
  const first = pageText.indexOf(textQuote);
  const start = selectionStart ?? first;
  const matches = !!textQuote && first !== -1 && pageText.indexOf(textQuote, first + 1) !== -1;
  const validStart = start >= 0 && pageText.slice(start, start + textQuote.length) === textQuote;
  const unique = validStart && (!matches || selectionStart !== undefined);
  return {
    page,
    rects,
    textQuote,
    prefix: unique ? pageText.slice(Math.max(0, start - 48), start) : "",
    suffix: unique ? pageText.slice(start + textQuote.length, start + textQuote.length + 48) : "",
  };
}

export function createPdfRegionAnchor(page: number, rects: PdfRect[]): PdfAnchor {
  return { page, rects, textQuote: "", prefix: "", suffix: "", selectionType: "region" };
}

export function validatePdfAnchor(anchor: PdfAnchor, pageText: string | null): boolean {
  if (!anchor.rects.length) return false;
  if (anchor.selectionType === "region") return true;
  if (!pageText || !anchor.textQuote) return false;
  const matches: number[] = [];
  for (let start = pageText.indexOf(anchor.textQuote); start !== -1; start = pageText.indexOf(anchor.textQuote, start + 1)) matches.push(start);
  if (matches.length === 1) return true;
  if (!anchor.prefix && !anchor.suffix) return false;
  const contextual = matches.filter((start) => {
    const prefix = pageText.slice(Math.max(0, start - anchor.prefix.length), start);
    const suffix = pageText.slice(start + anchor.textQuote.length, start + anchor.textQuote.length + anchor.suffix.length);
    return prefix === anchor.prefix && suffix === anchor.suffix;
  });
  return contextual.length === 1;
}

export function updatePdfFileOrphans<T extends Pick<Mark, "format" | "orphan" | "anchor">>(marks: T[], fileUnchanged: boolean): T[] {
  return marks.map((mark) => mark.format === "pdf" ? { ...mark, orphan: !fileUnchanged } : mark);
}
