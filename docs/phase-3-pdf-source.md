# LightMark Phase 3: PDF viewer and sidecar annotations (complete source)

Pinned dependency: `pdfjs-dist@6.5.438` (Node >=22.13 or >=24). No pdf-lib is used.

PDF.js core and worker URL are dynamically imported on PDF open. Vite bundles `pdf.worker.min.mjs`; no CDN is used. The predev/prebuild script copies CMaps and standard fonts to `static/pdfjs/` (1,965,793 bytes / 1.87 MiB).

PDF input uses PDF.js `PDFDataRangeTransport` backed by Rust `read_file_range`: 64 KiB chunks, max 1 MiB per command. The viewer renders pages within 1100 CSS pixels of the scroll viewport and releases distant canvases/text layers.

PDF anchors use `{ page, rects: [{x,y,width,height}], textQuote, prefix, suffix }`. Rectangles use the PDF page coordinate system with a bottom-left origin. File size and mtime changes mark existing PDF anchors orphan.

## Complete changed source files


### `package.json`

```json
{
  "name": "lightmark",
  "version": "0.1.0",
  "description": "",
  "type": "module",
  "scripts": {
    "dev": "vite dev",
    "predev": "node scripts/copy-pdfjs-assets.mjs",
    "build": "vite build",
    "prebuild": "node scripts/copy-pdfjs-assets.mjs",
    "test": "node --experimental-strip-types --test src/lib/fileTypes.test.mjs src/marks/anchor.test.mjs src/marks/pdfAnchor.test.mjs src/marks/store.test.mjs src/lib/recentFiles.test.mjs",
    "preview": "vite preview",
    "prepare": "svelte-kit sync || echo ''",
    "check": "svelte-kit sync && svelte-check --tsconfig ./tsconfig.json",
    "check:watch": "svelte-kit sync && svelte-check --tsconfig ./tsconfig.json --watch",
    "tauri": "tauri"
  },
  "license": "MIT",
  "dependencies": {
    "@tauri-apps/api": "^2",
    "@tauri-apps/plugin-dialog": "^2.8.4",
    "highlight.js": "^11.12.0",
    "marked": "^18.3.0",
    "pdfjs-dist": "6.5.438"
  },
  "devDependencies": {
    "@sveltejs/adapter-static": "^3.0.10",
    "@sveltejs/kit": "^2.65.1",
    "@sveltejs/vite-plugin-svelte": "^7.1.2",
    "@tauri-apps/cli": "^2",
    "svelte": "^5.56.3",
    "svelte-check": "^4.6.0",
    "typescript": "~6.0.3",
    "vite": "^8.0.16"
  }
}
```


### `scripts/copy-pdfjs-assets.mjs`

```javascript
import { cpSync, mkdirSync } from "node:fs";
import { join } from "node:path";

const root = process.cwd();
for (const asset of ["cmaps", "standard_fonts"]) {
  cpSync(join(root, "node_modules", "pdfjs-dist", asset), join(root, "static", "pdfjs", asset), {
    recursive: true,
    force: true,
  });
}
mkdirSync(join(root, "static", "pdfjs"), { recursive: true });
```


### `src/vite-env.d.ts`

```typescript
/// <reference types="vite/client" />

declare module "pdfjs-dist/build/pdf.worker.min.mjs?url" {
  const workerUrl: string;
  export default workerUrl;
}
```


### `src/lib/fileTypes.ts`

```typescript
export type ViewerKind = "text" | "markdown" | "code" | "pdf" | "unsupported";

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
  return codeExtensions.has(extension) ? "code" : "unsupported";
}

export function fileName(filePath: string): string {
  return filePath.split(/[\\/]/).pop() || filePath;
}
```


### `src/lib/fileTypes.test.mjs`

```javascript
import assert from "node:assert/strict";
import test from "node:test";
import { getFileType } from "./fileTypes.ts";

test("routes supported text, markdown, and code extensions case-insensitively", () => {
  assert.equal(getFileType("notes.TXT"), "text");
  assert.equal(getFileType("README.markdown"), "markdown");
  assert.equal(getFileType("src/main.rs"), "code");
  assert.equal(getFileType("types.d.ts"), "code");
  assert.equal(getFileType("scans/manual.PDF"), "pdf");
});

test("returns unsupported for unknown extensions and extensionless files", () => {
  assert.equal(getFileType("archive.docx"), "unsupported");
  assert.equal(getFileType("LICENSE"), "unsupported");
});
```


### `src/marks/types.ts`

```typescript
export type MarkType = "highlight" | "note";
export type MarkFormat = "text" | "code" | "markdown" | "pdf";

export type TextAnchor = {
  start: number;
  end: number;
  prefix: string;
  suffix: string;
  textQuote: string;
  textHash: string;
};

export type PdfRect = { x: number; y: number; width: number; height: number };

export type PdfAnchor = {
  page: number;
  rects: PdfRect[];
  textQuote: string;
  prefix: string;
  suffix: string;
};

export type MarkAnchor = TextAnchor | PdfAnchor;

export type Mark = {
  id: string;
  type: MarkType;
  format: MarkFormat;
  color: string;
  note: string;
  createdAt: number;
  updatedAt: number;
  anchor: MarkAnchor;
  orphan?: boolean;
};

export type Sidecar = {
  version: 1;
  file: string;
  fileSize: number;
  mtime: number;
  marks: Mark[];
};
```


### `src/marks/pdfAnchor.ts`

```typescript
import type { Mark, PdfAnchor, PdfRect } from "./types";

export type ViewportLike = {
  convertToPdfPoint(x: number, y: number): number[];
  convertToViewportPoint?(x: number, y: number): number[];
};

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

export function validatePdfAnchor(anchor: PdfAnchor, pageText: string | null): boolean {
  if (!pageText || !anchor.textQuote || !anchor.rects.length) return false;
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
```


### `src/marks/pdfAnchor.test.mjs`

```javascript
import assert from "node:assert/strict";
import test from "node:test";
import { createPdfAnchor, pdfRectToViewportCoordinates, rectToPdfCoordinates, validatePdfAnchor } from "./pdfAnchor.ts";
import { updatePdfFileOrphans } from "./pdfAnchor.ts";

test("converts viewport selection rectangles to bottom-left PDF coordinates", () => {
  const viewport = { convertToPdfPoint: (x, y) => [x / 2, 600 - y / 2] };
  assert.deepEqual(rectToPdfCoordinates(viewport, { left: 10, top: 20 }, { left: 30, top: 60, right: 70, bottom: 100 }), {
    x: 10, y: 560, width: 20, height: 20,
  });
});

test("projects saved PDF rectangles back to the current viewport", () => {
  const viewport = { convertToViewportPoint: (x, y) => [x * 2, (600 - y) * 2] };
  assert.deepEqual(pdfRectToViewportCoordinates(viewport, { x: 10, y: 560, width: 20, height: 20 }), {
    x: 20, y: 40, width: 40, height: 40,
  });
});

test("builds page anchors and validates text with quote context", () => {
  const pageText = "A before selected phrase after the sentence.";
  const anchor = createPdfAnchor(2, [{ x: 5, y: 10, width: 20, height: 4 }], "selected phrase", pageText);
  assert.equal(anchor.page, 2);
  assert.equal(anchor.prefix, "A before ");
  assert.equal(validatePdfAnchor(anchor, pageText), true);
  assert.equal(validatePdfAnchor(anchor, "A before changed phrase after the sentence."), false);
  assert.equal(validatePdfAnchor(anchor, null), false);
});

test("uses quote context to disambiguate repeated text on a page", () => {
  const source = "first target end then second target end";
  const anchor = createPdfAnchor(1, [{ x: 0, y: 0, width: 10, height: 4 }], "target", source, source.lastIndexOf("target"));
  assert.equal(validatePdfAnchor(anchor, source), true);
  assert.equal(validatePdfAnchor(anchor, "target between target"), false);
});

test("marks PDF anchors orphan when the PDF file fingerprint changes", () => {
  const marks = [
    { id: "pdf-1", format: "pdf", orphan: false, anchor: { page: 1, rects: [{ x: 1, y: 2, width: 3, height: 4 }], textQuote: "quote", prefix: "", suffix: "" } },
    { id: "text-1", format: "text", orphan: false, anchor: {} },
  ];
  assert.deepEqual(updatePdfFileOrphans(marks, true).map((mark) => mark.orphan), [false, false]);
  assert.deepEqual(updatePdfFileOrphans(marks, false).map((mark) => mark.orphan), [true, false]);
});
```


### `src/viewers/PdfViewer.svelte`

```svelte
<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import type { Mark, PdfAnchor, PdfRect } from "../marks/types";
  import { createPdfAnchor, pdfRectToViewportCoordinates, rectToPdfCoordinates, validatePdfAnchor } from "../marks/pdfAnchor";

  type Viewport = { width: number; height: number; scale: number; convertToPdfPoint(x: number, y: number): number[]; convertToViewportPoint(x: number, y: number): number[] };
  type PdfPage = { getViewport(options: { scale: number }): Viewport; getTextContent(): Promise<unknown>; render(options: { canvas: HTMLCanvasElement; canvasContext: CanvasRenderingContext2D; viewport: Viewport; transform?: number[] }): { promise: Promise<void>; cancel(): void } };
  type PdfDocument = { numPages: number; getPage(page: number): Promise<PdfPage> };
  type RangeTransport = { requestDataRange(begin: number, end: number): void; onDataRange(begin: number, chunk: Uint8Array | null): void; abort(): void };
  type PdfModule = { GlobalWorkerOptions: { workerSrc: string }; PDFDataRangeTransport: new (length: number, initialData: Uint8Array | null, progressiveDone?: boolean) => RangeTransport; getDocument(options: Record<string, unknown>): { promise: Promise<PdfDocument>; destroy(): Promise<void> }; TextLayer: new (options: { textContentSource: unknown; container: HTMLElement; viewport: Viewport }) => { render(): Promise<void>; cancel(): void } };
  type PdfSelection = { anchor: PdfAnchor; quote: string };
  type RangeTransportConstructor = PdfModule["PDFDataRangeTransport"];

  function createLocalRangeTransport(
    Base: RangeTransportConstructor,
    path: string,
    length: number,
    initialData: Uint8Array,
    onError: (error: unknown) => void,
  ): RangeTransport {
    const LocalRangeTransport = class extends Base {
      private cancelled = false;
      requestDataRange(begin: number, end: number) {
        void invoke<number[]>("read_file_range", { path, offset: begin, length: end - begin })
          .then((chunk: number[]) => { if (!this.cancelled) this.onDataRange(begin, new Uint8Array(chunk)); })
          .catch((error: unknown) => {
            if (this.cancelled) return;
            onError(error);
            this.onDataRange(begin, new Uint8Array());
          });
      }
      abort() { this.cancelled = true; }
    };
    return new LocalRangeTransport(length, initialData, initialData.length === length);
  }

  let { path, fileSize, marks, activeNoteId, fileUnchanged, jumpRequest, scrollRoot, onSelection, onAnchorValidation, onViewerError }: {
    path: string; fileSize: number; marks: Mark[]; activeNoteId: string | null; fileUnchanged: boolean;
    jumpRequest: { page: number; token: number } | null; scrollRoot: HTMLElement;
    onSelection: (selection: PdfSelection | null, quote: string) => void;
    onAnchorValidation: (id: string, valid: boolean) => void; onViewerError: (message: string) => void;
  } = $props();

  let pdf = $state<PdfDocument | null>(null);
  let pageCount = $state(0);
  let loading = $state(true);
  let renderedPages = $state<Record<number, boolean>>({});
  let pageSizes = $state<{ width: number; height: number }[]>([]);
  let basePageWidth = $state(612);
  let basePageHeight = $state(792);
  let pageScale = $state(1);
  let pageViewports: Record<number, { viewport: Viewport; pageText: string }> = {};
  let errorMessage = $state("");
  let generation = 0;
  let pdfModule: PdfModule | null = null;
  const renderTasks = new Map<number, { cancel(): void }>();
  const textLayers = new Map<number, { cancel(): void }>();
  const rendering = new Set<number>();
  const pageNumbers = $derived(Array.from({ length: pageCount }, (_, index) => index + 1));
  const pdfMarks = $derived(marks.filter((mark) => mark.format === "pdf" && "page" in mark.anchor));

  $effect(() => {
    const sourcePath = path;
    const sourceSize = fileSize;
    const currentGeneration = ++generation;
    let loadingTask: { promise: Promise<PdfDocument>; destroy(): Promise<void> } | null = null;
    let rangeTransport: RangeTransport | null = null;
    pdf = null; pageCount = 0; renderedPages = {}; pageViewports = {}; loading = true; errorMessage = "";
    if (!sourceSize) { loading = false; return; }
    void (async () => {
      try {
        const [moduleResult, workerResult] = await Promise.all([
          import("pdfjs-dist"),
          import("pdfjs-dist/build/pdf.worker.min.mjs?url"),
        ]);
        if (currentGeneration !== generation) return;
        const module = moduleResult as unknown as PdfModule;
        pdfModule = module;
        module.GlobalWorkerOptions.workerSrc = workerResult.default;
        const base = window.location.origin + import.meta.env.BASE_URL + "pdfjs/";
        const chunkSize = 64 * 1024;
        const initialData = new Uint8Array(await invoke<number[]>("read_file_range", { path: sourcePath, offset: 0, length: Math.min(sourceSize, chunkSize) }));
        if (currentGeneration !== generation) return;
        rangeTransport = createLocalRangeTransport(
          module.PDFDataRangeTransport,
          sourcePath,
          sourceSize,
          initialData,
          (error) => onViewerError("PDF 数据读取失败：" + String(error)),
        );
        loadingTask = module.getDocument({ range: rangeTransport, rangeChunkSize: chunkSize, cMapUrl: base + "cmaps/", cMapPacked: true, standardFontDataUrl: base + "standard_fonts/", useWorkerFetch: false, isEvalSupported: false, disableAutoFetch: true, disableStream: true });
        const document = await loadingTask.promise;
        if (currentGeneration !== generation) { await loadingTask.destroy(); return; }
        pdf = document;
        pageCount = document.numPages;
        const firstPage = await document.getPage(1);
        const firstViewport = firstPage.getViewport({ scale: 1 });
        basePageWidth = firstViewport.width; basePageHeight = firstViewport.height;
        pageScale = Math.max(0.45, Math.min(1.45, (scrollRoot.clientWidth - 56) / basePageWidth));
        pageSizes = Array.from({ length: document.numPages }, () => ({ width: basePageWidth, height: basePageHeight }));
        loading = false;
        requestAnimationFrame(updateVisiblePages);
        if (fileUnchanged) void validateAnchors(document, currentGeneration);
        else for (const mark of pdfMarks) onAnchorValidation(mark.id, false);
      } catch (error) {
        if (currentGeneration !== generation) return;
        loading = false; errorMessage = "PDF 无法打开：" + String(error); onViewerError(errorMessage);
      }
    })();
    return () => {
      generation++;
      rangeTransport?.abort();
      for (const task of renderTasks.values()) task.cancel();
      for (const layer of textLayers.values()) layer.cancel();
      void loadingTask?.destroy();
    };
  });

  $effect(() => {
    if (!pageCount) return;
    requestAnimationFrame(updateVisiblePages);
  });

  $effect(() => {
    const request = jumpRequest; const count = pageCount;
    if (!request || !count) return;
    const page = Math.max(1, Math.min(count, request.page));
    scrollRoot.querySelector<HTMLElement>(`[data-page-number="${page}"]`)?.scrollIntoView({ behavior: "smooth", block: "center" });
  });

  onMount(() => {
    if (!scrollRoot) return;
    const observer = new ResizeObserver(() => {
      if (!basePageWidth) return;
      const nextScale = Math.max(0.45, Math.min(1.45, (scrollRoot.clientWidth - 56) / basePageWidth));
      if (Math.abs(nextScale - pageScale) >= 0.02) {
        pageScale = nextScale;
        const active = Object.keys(renderedPages).filter((page) => renderedPages[Number(page)]).map(Number);
        for (const page of active) releasePage(page);
        for (const page of active) void renderPage(page);
      }
      updateVisiblePages();
    });
    observer.observe(scrollRoot);
    scrollRoot.addEventListener("scroll", updateVisiblePages, { passive: true });
    return () => { observer.disconnect(); scrollRoot.removeEventListener("scroll", updateVisiblePages); };
  });

  function updateVisiblePages() {
    if (!scrollRoot || !pageCount) return;
    const viewportBounds = scrollRoot.getBoundingClientRect();
    for (const element of scrollRoot.querySelectorAll<HTMLElement>("[data-page-number]")) {
      const page = Number(element.dataset.pageNumber);
      const bounds = element.getBoundingClientRect();
      const nearViewport = bounds.bottom >= viewportBounds.top - 1100 && bounds.top <= viewportBounds.bottom + 1100;
      if (nearViewport) void renderPage(page);
      else releasePage(page);
    }
  }

  async function validateAnchors(document: PdfDocument, currentGeneration: number) {
    const pageNumbers = [...new Set(pdfMarks.map((mark) => (mark.anchor as PdfAnchor).page))];
    await Promise.all(pageNumbers.map(async (pageNumber) => {
      try {
        const page = await document.getPage(pageNumber);
        const pageText = textItemsToText(await page.getTextContent());
        for (const mark of pdfMarks.filter((item) => (item.anchor as PdfAnchor).page === pageNumber)) {
          if (currentGeneration === generation) onAnchorValidation(mark.id, validatePdfAnchor(mark.anchor as PdfAnchor, pageText));
        }
      } catch {
        for (const mark of pdfMarks.filter((item) => (item.anchor as PdfAnchor).page === pageNumber)) onAnchorValidation(mark.id, false);
      }
    }));
  }

  async function renderPage(pageNumber: number) {
    if (!pdf || renderedPages[pageNumber] || rendering.has(pageNumber) || pageNumber < 1 || pageNumber > pageCount) return;
    const pageElement = scrollRoot.querySelector<HTMLElement>(`[data-page-number="${pageNumber}"]`);
    const canvas = pageElement?.querySelector<HTMLCanvasElement>("canvas.pdf-canvas");
    const textContainer = pageElement?.querySelector<HTMLElement>(".textLayer");
    const stack = pageElement?.querySelector<HTMLElement>(".pdf-page-stack");
    if (!pageElement || !canvas || !textContainer || !stack || !pdfModule) return;
    const currentGeneration = generation; rendering.add(pageNumber);
    try {
      const page = await pdf.getPage(pageNumber);
      if (currentGeneration !== generation) return;
      const viewport = page.getViewport({ scale: pageScale });
      pageSizes[pageNumber - 1] = { width: viewport.width / pageScale, height: viewport.height / pageScale };
      pageSizes = [...pageSizes]; pageElement.style.height = (viewport.height + 32) + "px";
      stack.style.width = viewport.width + "px"; stack.style.height = viewport.height + "px";
      canvas.width = Math.ceil(viewport.width * window.devicePixelRatio); canvas.height = Math.ceil(viewport.height * window.devicePixelRatio);
      canvas.style.width = viewport.width + "px"; canvas.style.height = viewport.height + "px";
      const context = canvas.getContext("2d", { alpha: false });
      if (!context) throw new Error("Canvas 2D context is unavailable");
      const transform = window.devicePixelRatio === 1 ? undefined : [window.devicePixelRatio, 0, 0, window.devicePixelRatio, 0, 0];
      const task = page.render({ canvas, canvasContext: context, viewport, transform });
      renderTasks.set(pageNumber, task); await task.promise;
      if (currentGeneration !== generation) return;
      const textContent = await page.getTextContent();
      const textLayer = new pdfModule.TextLayer({ textContentSource: textContent, container: textContainer, viewport });
      textLayers.set(pageNumber, textLayer); await textLayer.render();
      if (currentGeneration !== generation) return;
      const pageText = textContainer.textContent ?? "";
      pageViewports = { ...pageViewports, [pageNumber]: { viewport, pageText } };
      renderedPages = { ...renderedPages, [pageNumber]: true };
      for (const mark of pdfMarks.filter((item) => (item.anchor as PdfAnchor).page === pageNumber)) onAnchorValidation(mark.id, validatePdfAnchor(mark.anchor as PdfAnchor, pageText));
      requestAnimationFrame(updateVisiblePages);
    } catch (error) {
      if (currentGeneration === generation && !(error instanceof Error && error.name === "RenderingCancelledException")) errorMessage = "第 " + pageNumber + " 页渲染失败：" + String(error);
    } finally { rendering.delete(pageNumber); renderTasks.delete(pageNumber); }
  }

  function releasePage(pageNumber: number) {
    if (!renderedPages[pageNumber] && !rendering.has(pageNumber)) return;
    renderTasks.get(pageNumber)?.cancel(); textLayers.get(pageNumber)?.cancel();
    renderTasks.delete(pageNumber); textLayers.delete(pageNumber);
    pageViewports = Object.fromEntries(Object.entries(pageViewports).filter(([number]) => Number(number) !== pageNumber));
    const element = scrollRoot.querySelector<HTMLElement>(`[data-page-number="${pageNumber}"]`);
    const canvas = element?.querySelector<HTMLCanvasElement>("canvas.pdf-canvas");
    const layer = element?.querySelector<HTMLElement>(".textLayer");
    if (canvas) { canvas.width = 0; canvas.height = 0; }
    if (layer) layer.replaceChildren();
    renderedPages = { ...renderedPages, [pageNumber]: false };
  }

  function textItemsToText(content: unknown): string {
    const items = (content as { items?: Array<{ str?: string }> }).items ?? [];
    return items.map((item) => item.str ?? "").join("");
  }

  function pdfRects(mark: Mark): Array<{ left: number; top: number; width: number; height: number }> {
    if (mark.format !== "pdf" || !("page" in mark.anchor)) return [];
    const viewport = pageViewports[mark.anchor.page]?.viewport;
    if (!viewport) return [];
    return mark.anchor.rects.flatMap((rect) => {
      const projected = pdfRectToViewportCoordinates(viewport, rect);
      return projected ? [{ left: projected.x, top: projected.y, width: projected.width, height: projected.height }] : [];
    });
  }

  function pageMarks(page: number) { return pdfMarks.filter((mark) => (mark.anchor as PdfAnchor).page === page && !mark.orphan); }

  function contextMenu(event: MouseEvent, pageNumber: number) {
    event.preventDefault();
    const selection = window.getSelection();
    if (!selection || selection.isCollapsed || selection.rangeCount === 0) { onSelection(null, ""); return; }
    const range = selection.getRangeAt(0);
    const startPage = range.startContainer.parentElement?.closest<HTMLElement>("[data-page-number]");
    const endPage = range.endContainer.parentElement?.closest<HTMLElement>("[data-page-number]");
    const quote = range.toString();
    const view = pageViewports[pageNumber];
    const stack = scrollRoot.querySelector<HTMLElement>(`[data-page-number="${pageNumber}"] .pdf-page-stack`);
    if (!quote || !view || !stack || startPage !== endPage) { onSelection(null, quote); return; }
    const bounds = stack.getBoundingClientRect();
    const rects: PdfRect[] = Array.from(range.getClientRects()).filter((rect) => rect.width > 0 && rect.height > 0).map((rect) => rectToPdfCoordinates(view.viewport, bounds, rect));
    const textLayer = stack.querySelector<HTMLElement>(".textLayer");
    let startOffset = -1;
    if (textLayer && textLayer.contains(range.startContainer)) {
      const before = document.createRange(); before.selectNodeContents(textLayer); before.setEnd(range.startContainer, range.startOffset); startOffset = before.toString().length;
    }
    onSelection({ anchor: createPdfAnchor(pageNumber, rects, quote, view.pageText, startOffset < 0 ? undefined : startOffset), quote }, quote);
  }
</script>

<div class="pdf-viewer">
  {#if loading}<div class="pdf-state">正在打开 PDF…</div>
  {:else if errorMessage}<div class="pdf-state pdf-error">{errorMessage}</div>
  {:else if pdf}
    <div class="pdf-toolbar"><span>PDF</span><span>{pageCount} 页</span></div>
    <div class="pdf-pages" role="region" aria-label="PDF 页面" oncontextmenu={(event) => { const page = (event.target as HTMLElement).closest<HTMLElement>("[data-page-number]"); contextMenu(event, Number(page?.dataset.pageNumber ?? 1)); }}>
      {#each pageNumbers as pageNumber (pageNumber)}
        {@const size = pageSizes[pageNumber - 1] ?? { width: basePageWidth, height: basePageHeight }}
        <section class="pdf-page" data-page-number={pageNumber} style="height:{size.height * pageScale + 32}px">
          <div class="pdf-page-stack" style="width:{size.width * pageScale}px;height:{size.height * pageScale}px">
            <canvas class="pdf-canvas"></canvas>
            <div class="textLayer"></div>
            {#if renderedPages[pageNumber]}
      <div class="pdf-overlay" aria-hidden="true">
                {#each pageMarks(pageNumber) as mark (mark.id)}
                  {#each pdfRects(mark) as rect, index (mark.id + ":" + index)}
                    <span class="pdf-mark" data-lightmark-id={mark.id} data-lightmark-type={mark.type} class:pdf-note={mark.type === "note"} class:pdf-flash={activeNoteId === mark.id} style="left:{rect.left}px;top:{rect.top}px;width:{rect.width}px;height:{rect.height}px;--pdf-mark-color:{mark.color}"></span>
                  {/each}
                {/each}
              </div>
            {/if}
          </div>
          <div class="pdf-page-number">{pageNumber}</div>
        </section>
      {/each}
    </div>
  {/if}
  {#if errorMessage && !loading}<div class="pdf-inline-error">{errorMessage}</div>{/if}
</div>

<style>
  .pdf-viewer { min-height: 100%; background: #f2f3f5; }
  .pdf-toolbar { position: sticky; top: 0; z-index: 4; display: flex; justify-content: space-between; padding: 7px 14px; border-bottom: 1px solid #e4e6ea; background: #ffffffed; color: #747b87; font-size: 11px; }
  .pdf-pages { padding: 18px 12px 32px; }
  .pdf-page { position: relative; width: 100%; display: flex; justify-content: center; margin: 0 auto 22px; }
  .pdf-page-stack { position: relative; flex: 0 0 auto; overflow: hidden; background: white; box-shadow: 0 2px 10px #18202b1a; }
  .pdf-canvas { position: absolute; inset: 0; display: block; }
  .textLayer { --scale-factor: 1; --total-scale-factor: 1; --min-font-size: 1; --min-font-size-inv: 1; position: absolute; inset: 0; overflow: hidden; color-scheme: only light; text-align: initial; line-height: 1; letter-spacing: normal; word-spacing: normal; text-size-adjust: none; -webkit-text-size-adjust: none; forced-color-adjust: none; transform-origin: 0 0; user-select: text; }
  .textLayer :global(:is(span, br)) { position: absolute; color: transparent; white-space: pre; cursor: text; transform-origin: 0 0; user-select: text; }
  .textLayer :global(> :not(.markedContent)), .textLayer :global(.markedContent span:not(.markedContent)) { z-index: 1; font-size: calc(var(--total-scale-factor) * var(--font-height, 0)); transform: rotate(var(--rotate, 0deg)) scaleX(var(--scale-x, 1)); }
  .textLayer :global(.markedContent) { display: contents; }
  .pdf-overlay { position: absolute; inset: 0; z-index: 2; pointer-events: none; }
  .pdf-mark { position: absolute; border-radius: 2px; background: color-mix(in srgb, var(--pdf-mark-color) 54%, transparent); }
  .pdf-note { border-bottom: 2px solid var(--pdf-mark-color); background: color-mix(in srgb, var(--pdf-mark-color) 22%, transparent); }
  .pdf-flash { animation: pdf-flash 1.6s ease-out 2; }
  @keyframes pdf-flash { 0%,100% { filter: none; } 30% { filter: saturate(1.8) brightness(.9); outline: 2px solid var(--pdf-mark-color); } }
  .pdf-page-number { position: absolute; right: 8px; bottom: 4px; color: #979eaa; font-size: 10px; }
  .pdf-state { padding: 38px 20px; color: #818894; text-align: center; font-size: 12px; }
  .pdf-error,.pdf-inline-error { color: #b85b53; }
  .pdf-inline-error { padding: 5px 14px; font-size: 10px; }
</style>
```


### `src/App.svelte`

```svelte
<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { open } from "@tauri-apps/plugin-dialog";
  import { fileName, getFileType } from "./lib/fileTypes";
  import type { ViewerKind } from "./lib/fileTypes";
  import TextViewer from "./viewers/TextViewer.svelte";
  import CodeViewer from "./viewers/CodeViewer.svelte";
  import MarkdownViewer from "./viewers/MarkdownViewer.svelte";
  import PdfViewer from "./viewers/PdfViewer.svelte";
  import { createTextAnchor, decorateTextRanges, markdownQuoteRange, markdownSelectionOffsets, resolveTextAnchor, selectedQuote, selectionOffsets, type ResolvedAnchor } from "./marks/anchor";
  import { createMark, emptySidecar, readSidecar, updateNoteMark, writeSidecar, visibleNotes } from "./marks/store";
  import type { Mark, MarkFormat, Sidecar } from "./marks/types";
  import type { PdfAnchor } from "./marks/types";
import { updatePdfFileOrphans } from "./marks/pdfAnchor";
  import { addRecentFile, parseRecentFiles, RECENT_FILES_KEY } from "./lib/recentFiles";

  type FileEntry = { path: string; name: string };
  let files = $state<FileEntry[]>([]);
  let recentFiles = $state<string[]>([]);
  let selectedPath = $state("");
  let content = $state("");
  let pdfFileSize = $state(0);
  let pdfFileUnchanged = $state(true);
  let pdfJumpRequest = $state<{ page: number; token: number } | null>(null);
  let pdfSelection: { anchor: PdfAnchor; quote: string } | null = null;
  let viewer = $state<ViewerKind>("unsupported");
  let message = $state("");
  let busy = $state(false);
  let viewerRoot = $state<HTMLDivElement | null>(null);
  let marks = $state<Mark[]>([]);
  let sidecar = $state<Sidecar | null>(null);
  let activeColor = $state("#ffe58f");
  let markError = $state("");
  let decorationRun = 0;
  let viewerRenderVersion = $state(0);
  type TextSelectionSnapshot = { kind: "text"; start: number; end: number; quote: string; path: string; source: string };
  type PdfSelectionSnapshot = { kind: "pdf"; anchor: PdfAnchor; quote: string; path: string; source: string };
  type SelectionSnapshot = TextSelectionSnapshot | PdfSelectionSnapshot;
  let contextMenu = $state<{ x: number; y: number; selection: SelectionSnapshot | null; highlightIds: string[]; unmappedQuote: string } | null>(null);
  let noteDraft = $state<{ selection: SelectionSnapshot; text: string; markId?: string } | null>(null);
  let activeNoteId = $state<string | null>(null);
  let saving = $state(false);
  let navigationRun = 0;
  let workspaceRoot: HTMLDivElement;
  let marksListRoot: HTMLDivElement;
  let connectorPaths = $state<{ id: string; path: string; color: string }[]>([]);
  const notes = $derived(visibleNotes(marks));

  onMount(() => {
    try { recentFiles = parseRecentFiles(localStorage.getItem(RECENT_FILES_KEY)); }
    catch { recentFiles = []; }
    const observer = new ResizeObserver(updateConnectors);
    if (workspaceRoot) observer.observe(workspaceRoot);
    if (viewerRoot) observer.observe(viewerRoot);
    if (marksListRoot) observer.observe(marksListRoot);
    window.addEventListener("resize", updateConnectors);
    return () => {
      observer.disconnect();
      window.removeEventListener("resize", updateConnectors);
    };
  });

  const extension = $derived(selectedPath.split(".").pop()?.toLowerCase() ?? "");
  const currentName = $derived(selectedPath ? fileName(selectedPath) : "尚未打开文件");

  async function chooseFile() {
    const selected = await open({ multiple: false, directory: false });
    if (typeof selected === "string") await loadFile(selected);
  }

  async function chooseFolder() {
    const selected = await open({ multiple: false, directory: true });
    if (typeof selected !== "string") return;
    busy = true;
    try {
      files = await invoke<FileEntry[]>("list_supported_files", { path: selected });
      if (files.length) await loadFile(files[0].path);
      else message = "此文件夹中没有支持的 txt、md 或代码文件。";
    } catch (error) {
      message = `读取文件夹失败：${String(error)}`;
    } finally { busy = false; }
  }

  async function loadFile(path: string) {
    contextMenu = null;
    noteDraft = null;
    activeNoteId = null;
    pdfSelection = null;
    selectedPath = path;
    viewer = getFileType(path);
    if (viewer === "unsupported") {
      content = "";
      pdfFileSize = 0;
      marks = [];
      sidecar = null;
      message = `暂不支持 ${fileName(path)}。当前支持 TXT、Markdown 和常见代码文件。`;
      return;
    }
    busy = true;
    message = "";
    markError = "";
    try {
      let currentPdfInfo: { fileSize: number; mtime: number } | null = null;
      if (viewer === "pdf") {
        currentPdfInfo = await invoke<{ fileSize: number; mtime: number }>("get_file_info", { path });
        pdfFileSize = currentPdfInfo.fileSize;
        content = "";
      } else {
        pdfFileSize = 0;
        content = await invoke<string>("read_text_file", { path });
      }
      if (!files.some((file) => file.path === path)) files = [{ path, name: fileName(path) }, ...files];
      recentFiles = addRecentFile(recentFiles, path);
      try { localStorage.setItem(RECENT_FILES_KEY, JSON.stringify(recentFiles)); }
      catch { /* Recent history is optional when local storage is unavailable. */ }
      try {
        const storedSidecar = await readSidecar(path);
        sidecar = storedSidecar ?? emptySidecar(path);
        if (viewer === "pdf" && currentPdfInfo) {
          const hasPdfMarks = storedSidecar?.marks.some((mark) => mark.format === "pdf") ?? false;
          pdfFileUnchanged = !hasPdfMarks || (sidecar.fileSize === currentPdfInfo.fileSize && sidecar.mtime === currentPdfInfo.mtime);
          marks = updatePdfFileOrphans(sidecar.marks, pdfFileUnchanged);
          sidecar = { ...sidecar, marks };
          if (!pdfFileUnchanged) markError = "PDF 文件已更改，现有标记已标为孤立";
        } else {
          pdfFileUnchanged = true;
          marks = sidecar.marks;
          await validateMarks(content, marks);
        }
      } catch (error) {
        sidecar = emptySidecar(path);
        marks = [];
        markError = `无法读取标记文件：${String(error)}`;
      }
    } catch (error) {
      content = "";
      marks = [];
      sidecar = null;
      message = `无法读取文件：${String(error)}`;
    } finally { busy = false; }
  }

  async function validateMarks(source: string, items: Mark[]) {
    const checked = await Promise.all(items.filter((mark) => mark.format !== "pdf").map(async (mark) => ({
      ...mark,
      orphan: (await resolveTextAnchor(source, mark.anchor as import("./marks/types").TextAnchor)).orphan,
    })));
    marks = checked;
  }

  $effect(() => {
    const root = viewerRoot;
    const source = content;
    const currentMarks = marks;
    const currentViewer = viewer;
    const selectedNote = activeNoteId;
    const renderVersion = viewerRenderVersion;
    void renderVersion;
    if (!root || currentViewer === "pdf") return;
    const run = ++decorationRun;
    void (async () => {
      const ranges = new Map<string, ResolvedAnchor>();
      for (const mark of currentMarks) {
        if (mark.format === "pdf" || !("start" in mark.anchor)) continue;
        const checked = await resolveTextAnchor(source, mark.anchor);
        if (checked.orphan) continue;
        if (currentViewer === "markdown") {
          const domRange = markdownQuoteRange(root, mark.anchor.textQuote);
          if (!domRange) continue;
          ranges.set(mark.id, { ...domRange, orphan: false });
        } else ranges.set(mark.id, checked);
      }
      if (run !== decorationRun) return;
      decorateTextRanges(root, currentMarks, ranges, selectedNote);
      requestAnimationFrame(updateConnectors);
      if (selectedNote) root.querySelector<HTMLElement>(`[data-lightmark-id="${CSS.escape(selectedNote)}"]`)?.scrollIntoView({ behavior: "smooth", block: "center" });
      const nextMarks = currentMarks.map((mark) => ({ ...mark, orphan: !ranges.has(mark.id) }));
      if (nextMarks.some((mark, index) => mark.orphan !== currentMarks[index]?.orphan)) marks = nextMarks;
    })();
  });

  function selectedRange() {
    if (!viewerRoot || !content) return null;
    return viewer === "markdown" ? markdownSelectionOffsets(viewerRoot, content) : selectionOffsets(viewerRoot, content);
  }

  function pdfSelectionChanged(selection: { anchor: PdfAnchor; quote: string } | null, quote: string) {
    pdfSelection = selection;
    if (quote) markError = "";
  }

  function pdfAnchorValidation(id: string, valid: boolean) {
    const current = marks.find((mark) => mark.id === id);
    if (!current || current.orphan) return;
    const updated = marks.map((mark) => mark.id === id ? { ...mark, orphan: !valid } : mark);
    marks = updated;
    if (sidecar) sidecar = { ...sidecar, marks: updated };
  }

  function openSelectionMenu(event: MouseEvent) {
    // The document surface always owns its context menu, even for unmappable selections.
    event.preventDefault();
    contextMenu = null;
    if (busy || saving || message || !sidecar) return;
    const selected = viewer === "pdf" && pdfSelection
      ? pdfSelection
      : selectedRange();
    const quote = viewerRoot ? selectedQuote(viewerRoot) : "";
    const target = event.target instanceof Element ? event.target.closest<HTMLElement>("[data-lightmark-id]") : null;
    const highlightIds = marks.filter((mark) => mark.type === "highlight" && mark.id === target?.dataset.lightmarkId).map((mark) => mark.id);
    if (!selected && !highlightIds.length && !quote) {
      markError = "";
      return;
    }
    contextMenu = {
      x: Math.max(8, Math.min(event.clientX, window.innerWidth - 210)),
      y: Math.max(8, Math.min(event.clientY, window.innerHeight - 190)),
      selection: selected ? ("anchor" in selected
        ? { kind: "pdf", ...selected, path: selectedPath, source: selectedPath + ":" + pdfFileSize }
        : { kind: "text", ...selected, path: selectedPath, source: content }) : null,
      highlightIds,
      unmappedQuote: !selected ? quote : "",
    };
    markError = "";
  }

  function updateConnectors() {
    if (!workspaceRoot || !viewerRoot || !marksListRoot) {
      connectorPaths = [];
      return;
    }
    const workspace = workspaceRoot.getBoundingClientRect();
    const viewer = viewerRoot.getBoundingClientRect();
    const notesPane = marksListRoot.getBoundingClientRect();
    const paths: typeof connectorPaths = [];
    for (const note of notes) {
      if (note.orphan) continue;
      const anchor = viewerRoot.querySelector<HTMLElement>(`[data-lightmark-id="${CSS.escape(note.id)}"]`);
      const card = marksListRoot.querySelector<HTMLElement>(`[data-note-id="${CSS.escape(note.id)}"]`);
      if (!anchor || !card) continue;
      const rects = Array.from(anchor.getClientRects());
      const source = rects.at(-1);
      const target = card.getBoundingClientRect();
      if (!source || source.bottom < viewer.top || source.top > viewer.bottom || target.bottom < notesPane.top || target.top > notesPane.bottom) continue;
      const startX = source.right - workspace.left + 2;
      const startY = source.top + source.height / 2 - workspace.top;
      const endX = target.left - workspace.left - 5;
      const endY = target.top + Math.min(target.height / 2, 32) - workspace.top;
      const bendX = Math.max(startX + 8, endX - 20);
      paths.push({
        id: note.id,
        color: note.color,
        path: `M ${startX} ${startY} L ${bendX} ${startY} L ${endX} ${endY}`,
      });
    }
    connectorPaths = paths;
  }

  function useMenuAction(type: Mark["type"]) {
    const snapshot = contextMenu?.selection;
    contextMenu = null;
    if (!snapshot) return;
    if (type === "note") noteDraft = { selection: snapshot, text: "" };
    else void addMark(type, snapshot);
  }

  async function addMark(type: Mark["type"], selected: SelectionSnapshot, note = "") {
    const sourceKey = selected.kind === "pdf" ? selectedPath + ":" + pdfFileSize : content;
    if (saving || !sidecar || selected.path !== selectedPath || selected.source !== sourceKey) return;
    saving = true;
    const format: MarkFormat = selected.kind === "pdf" ? "pdf" : viewer === "text" ? "text" : viewer === "markdown" ? "markdown" : "code";
    try {
      const anchor = selected.kind === "pdf" ? selected.anchor : await createTextAnchor(content, selected.start, selected.end);
      const mark = createMark(format, type, anchor, note.trim(), type === "note" ? "#dc6666" : activeColor);
      sidecar = await writeSidecar(selectedPath, { ...sidecar, marks: [...sidecar.marks, mark] });
      marks = sidecar.marks;
      if (viewer === "pdf") pdfFileUnchanged = true;
      if (type === "note") activeNoteId = mark.id;
      noteDraft = null;
      markError = "";
      window.getSelection()?.removeAllRanges();
    } catch (error) { markError = `保存标记失败：${String(error)}`; }
    finally { saving = false; }
  }

  async function removeMark(id: string) {
    if (!selectedPath || !sidecar || saving) return;
    saving = true;
    try {
      sidecar = await writeSidecar(selectedPath, { ...sidecar, marks: sidecar.marks.filter((mark) => mark.id !== id) });
      marks = sidecar.marks;
      if (activeNoteId === id) activeNoteId = null;
      markError = "";
    } catch (error) { markError = `删除标记失败：${String(error)}`; }
    finally { saving = false; }
  }

  function editNote(mark: Mark, event: MouseEvent) {
    event.stopPropagation();
    if (saving || mark.type !== "note") return;
    activeNoteId = mark.id;
    const selection: SelectionSnapshot = "page" in mark.anchor
      ? { kind: "pdf", anchor: mark.anchor, quote: mark.anchor.textQuote, path: selectedPath, source: selectedPath + ":" + pdfFileSize }
      : { kind: "text", start: mark.anchor.start, end: mark.anchor.end, quote: mark.anchor.textQuote, path: selectedPath, source: content };
    noteDraft = { markId: mark.id, text: mark.note, selection };
  }

  async function saveNoteDraft() {
    if (!noteDraft) return;
    if (!noteDraft.markId) {
      await addMark("note", noteDraft.selection, noteDraft.text);
      return;
    }
    const expectedSource = noteDraft.selection.kind === "pdf" ? selectedPath + ":" + pdfFileSize : content;
    if (!sidecar || saving || noteDraft.selection.path !== selectedPath || noteDraft.selection.source !== expectedSource) return;
    saving = true;
    try {
      const mark = sidecar.marks.find((item) => item.id === noteDraft!.markId);
      if (!mark) throw new Error("批注已不存在");
      const updated = updateNoteMark(mark, noteDraft.text);
      sidecar = await writeSidecar(selectedPath, {
        ...sidecar,
        marks: sidecar.marks.map((item) => item.id === updated.id ? updated : item),
      });
      marks = sidecar.marks;
      noteDraft = null;
      markError = "";
    } catch (error) { markError = `更新批注失败：${String(error)}`; }
    finally { saving = false; }
  }

  async function closeFile(path: string, event?: MouseEvent) {
    event?.stopPropagation();
    if (saving) return;
    files = files.filter((file) => file.path !== path);
    if (path !== selectedPath) return;
    const nextPath = files[0]?.path;
    if (nextPath) {
      await loadFile(nextPath);
      return;
    }
    selectedPath = "";
    content = "";
    pdfFileSize = 0;
    viewer = "unsupported";
    marks = [];
    sidecar = null;
    activeNoteId = null;
    markError = "";
    message = "";
  }

  async function jumpToMark(mark: Mark) {
    if (mark.orphan || !viewerRoot) return;
    if ("page" in mark.anchor) {
      activeNoteId = mark.id;
      pdfJumpRequest = { page: mark.anchor.page, token: (pdfJumpRequest?.token ?? 0) + 1 };
      return;
    }
    const run = ++navigationRun;
    const source = content;
    if (!("start" in mark.anchor)) return;
    const checked = await resolveTextAnchor(source, mark.anchor);
    if (run !== navigationRun || source !== content) return;
    const range = viewer === "markdown" ? markdownQuoteRange(viewerRoot, mark.anchor.textQuote) : checked;
    if (checked.orphan || !range) {
      marks = marks.map((item) => item.id === mark.id ? { ...item, orphan: true } : item);
      markError = "此批注关联的原文已失效。";
      return;
    }
    activeNoteId = mark.id;
    viewerRoot.querySelector<HTMLElement>(`[data-lightmark-id="${CSS.escape(mark.id)}"]`)?.scrollIntoView({ behavior: "smooth", block: "center" });
  }

  function dismissMenus(event: PointerEvent) {
    if (!(event.target instanceof Element) || !event.target.closest(".selection-menu")) contextMenu = null;
  }

  function handleKey(event: KeyboardEvent) {
    if (event.key === "Escape") {
      contextMenu = null;
      if (!saving) noteDraft = null;
    }
  }

  function suppressNativeContextMenu(event: MouseEvent) {
    event.preventDefault();
  }

  function openNoteDialog(dialog: HTMLDialogElement) {
    dialog.showModal();
    dialog.querySelector<HTMLTextAreaElement>("textarea")?.focus();
  }
</script>

<svelte:head><title>LightMark</title><meta name="description" content="轻量本地文档查看器" /></svelte:head>
<svelte:window onpointerdown={dismissMenus} onkeydown={handleKey} onblur={() => contextMenu = null} oncontextmenu={suppressNativeContextMenu} />

<div class="app-shell">
  <header class="topbar">
    <div class="brand"><span class="brand-mark">L</span><span>LightMark</span></div>
    <div class="actions">
      <button class="secondary" onclick={chooseFolder} disabled={busy || saving}>打开文件夹</button>
      <button class="primary" onclick={chooseFile} disabled={busy || saving}><span>＋</span> 打开文件</button>
    </div>
  </header>

  <div class="workspace" bind:this={workspaceRoot}>
    <svg class="comment-connectors" aria-hidden="true">
      {#each connectorPaths as connector (connector.id)}
        <path d={connector.path} stroke={connector.color} />
      {/each}
    </svg>
    <aside class="sidebar left">
      <div class="section-title"><span>打开的文件</span><span class="count">{files.length}</span></div>
      {#if files.length}
        <nav class="file-list" aria-label="文件列表">
          {#each files as file (file.path)}
            <div class="file-row-wrap" class:active={file.path === selectedPath}>
            <button class="file-row" onclick={() => loadFile(file.path)} disabled={busy || saving} title={file.path}>
              <span class="file-icon">{getFileType(file.path) === "code" ? "‹›" : getFileType(file.path) === "markdown" ? "M" : "T"}</span>
              <span class="file-name">{file.name}</span>
            </button>
            <button class="close-file" aria-label={`关闭 ${file.name}`} title="关闭文件" disabled={busy || saving} onclick={(event) => closeFile(file.path, event)}>×</button>
            </div>
          {/each}
        </nav>
      {/if}
      <div class="section-title recent-title"><span>最近打开</span><span class="count">{recentFiles.length}</span></div>
      {#if recentFiles.length}
        <nav class="recent-list" aria-label="最近打开的文件">
          {#each recentFiles as path (path)}
            <button class="recent-row" class:active={path === selectedPath} onclick={() => loadFile(path)} disabled={busy || saving} title={path}>
              <span class="recent-dot">↻</span><span class="file-name">{fileName(path)}</span>
            </button>
          {/each}
        </nav>
      {/if}
    </aside>

    <main class="viewer-panel">
      <div class="document-bar"><div><div class="doc-title">{selectedPath ? currentName : ""}</div><div class="doc-subtitle">{selectedPath}</div></div></div>
      {#if selectedPath && !message && viewer !== "unsupported"}
        <div class="mark-toolbar">
          <label title="标记颜色"><span>颜色</span><input type="color" bind:value={activeColor} /></label>
          {#if markError}<span class="toolbar-error">{markError}</span>{/if}
        </div>
      {/if}
      <div class="document-content" role="region" aria-label="文档内容" bind:this={viewerRoot} oncontextmenu={openSelectionMenu} onscroll={() => { contextMenu = null; updateConnectors(); }}>
        {#if busy}<div class="empty-state"><span class="spinner"></span><p>正在读取文件…</p></div>
        {:else if message}<div class="empty-state"><div class="empty-icon">{selectedPath ? "!" : "↗"}</div><p>{message}</p></div>
        {:else if viewer === "text"}<TextViewer {content} />
        {:else if viewer === "markdown"}<MarkdownViewer {content} onRendered={() => viewerRenderVersion++} />
        {:else if viewer === "code"}<CodeViewer {content} {extension} onRendered={() => viewerRenderVersion++} />
        {:else if viewer === "pdf" && viewerRoot}<PdfViewer path={selectedPath} fileSize={pdfFileSize} {marks} {activeNoteId} fileUnchanged={pdfFileUnchanged} jumpRequest={pdfJumpRequest} scrollRoot={viewerRoot} onSelection={pdfSelectionChanged} onAnchorValidation={pdfAnchorValidation} onViewerError={(error) => markError = error} />
        {/if}
      </div>
      <footer class="statusbar"><span>{content.length ? `${content.length.toLocaleString()} 字符` : ""}</span></footer>
    </main>

    <aside class="sidebar right">
      <div class="section-title">批注 <span class="count">{notes.length}</span></div>
      <div class="marks-list" bind:this={marksListRoot} onscroll={updateConnectors}>
        {#if markError}<div class="mark-error">{markError}</div>{/if}
        {#if notes.length}
          {#each notes as mark (mark.id)}
            <div class="mark-card" class:orphan={mark.orphan} class:active-note={activeNoteId === mark.id} data-note-id={mark.id}>
              <button class="mark-open" onclick={() => jumpToMark(mark)} disabled={mark.orphan}>
                <span class="mark-note">{mark.note}</span>
                {#if mark.orphan}<span class="orphan-label">原文已失效</span>{/if}
              </button>
              <div class="note-actions-inline">
                <button class="edit-mark" aria-label="修改批注" title="修改批注" disabled={saving} onclick={(event) => editNote(mark, event)}>✎</button>
                <button class="delete-mark" aria-label="删除批注" title="删除批注" disabled={saving} onclick={() => removeMark(mark.id)}>×</button>
              </div>
            </div>
          {/each}
        {:else}
          <div class="marks-empty"><div class="mark-symbol">✳</div><strong>还没有批注</strong></div>
        {/if}
      </div>
    </aside>
  </div>
</div>

{#if contextMenu}
  <div class="selection-menu" role="group" aria-label="选区操作" style={`left:${contextMenu.x}px;top:${contextMenu.y}px`}>
    <button disabled={saving || !contextMenu.selection} onclick={() => useMenuAction("highlight")}>高亮选中文字</button>
    <button disabled={saving || !contextMenu.selection} onclick={() => useMenuAction("note")}>添加批注</button>
    <label>颜色<input aria-label="高亮颜色" type="color" bind:value={activeColor} /></label>
    {#if contextMenu.unmappedQuote}<span class="menu-hint">选区无法唯一关联原文</span>{/if}
    {#if contextMenu.highlightIds.length}
      <button class="remove-highlight" disabled={saving} onclick={() => {
        const id = contextMenu?.highlightIds[0];
        contextMenu = null;
        if (id) void removeMark(id);
      }}>取消此处高亮</button>
    {/if}
  </div>
{/if}

{#if noteDraft}
    <dialog class="note-dialog" use:openNoteDialog aria-labelledby="note-dialog-title" oncancel={(event) => { event.preventDefault(); if (!saving) noteDraft = null; }}>
      <h2 id="note-dialog-title">{noteDraft.markId ? "修改批注" : "添加批注"}</h2>
      <p class="note-source">{noteDraft.selection.quote}</p>
      <label for="note-input">批注内容</label>
      <textarea id="note-input" rows="4" bind:value={noteDraft.text} placeholder="写下你的批注…" disabled={saving}></textarea>
      {#if markError}<p class="mark-error">{markError}</p>{/if}
      <div class="note-actions">
        <button disabled={saving} onclick={() => noteDraft = null}>取消</button>
        <button class="primary" disabled={saving || !noteDraft.text.trim()} onclick={saveNoteDraft}>{saving ? "保存中…" : "保存批注"}</button>
      </div>
    </dialog>
{/if}

<style>
  .comment-connectors { position: absolute; inset: 0; z-index: 4; width: 100%; height: 100%; overflow: visible; pointer-events: none; }
  .comment-connectors path { fill: none; stroke-width: 1.35; opacity: .88; vector-effect: non-scaling-stroke; }
  :global(mark[data-lightmark-type="note"]) { background: color-mix(in srgb, var(--mark-color) 23%, transparent); border-bottom: 2px solid var(--mark-color); border-radius: 1px; }
  :global(mark[data-lightmark-type="note"][data-active-note="true"]) { background: color-mix(in srgb, var(--mark-color) 42%, transparent); outline: 1px solid color-mix(in srgb, var(--mark-color) 72%, transparent); }
  :global(mark[data-lightmark-type="highlight"]) { border-radius: 2px; }
  .selection-menu { position: fixed; z-index: 50; width: 200px; padding: 5px; border: 1px solid var(--line); border-radius: 9px; background: white; box-shadow: 0 6px 24px #20242b22; }
  .selection-menu button, .selection-menu label { display: flex; align-items: center; justify-content: space-between; width: 100%; padding: 9px 10px; border: 0; border-radius: 5px; background: white; text-align: left; font-size: 12px; color: var(--text); }
  .selection-menu button:hover { background: #edf1ff; }
  .selection-menu input { width: 27px; height: 24px; border: 0; padding: 0; cursor: pointer; }
  .selection-menu .remove-highlight { color: #b85b53; border-top: 1px solid var(--line); }
  .selection-menu .menu-hint { display: block; padding: 7px 10px; color: #9a6570; font-size: 10px; line-height: 1.45; }
  .note-dialog::backdrop { background: #20242b33; }
  .note-dialog { width: min(440px, calc(100% - 40px)); padding: 24px; border: 0; border-radius: 12px; background: white; box-shadow: 0 12px 50px #20242b33; }
  .note-dialog h2 { margin: 0 0 15px; font-size: 16px; }
  .note-source { max-height: 72px; overflow: auto; padding-left: 10px; border-left: 3px solid #dce5ff; color: #9299a6; font-size: 12px; white-space: pre-wrap; overflow-wrap: anywhere; }
  .note-dialog label { display: block; margin: 15px 0 7px; color: #727a88; font-size: 12px; }
  .note-dialog textarea { box-sizing: border-box; width: 100%; padding: 10px; border: 1px solid #dfe3eb; border-radius: 7px; resize: vertical; font: inherit; font-size: 13px; }
  .note-actions { display: flex; justify-content: flex-end; gap: 8px; margin-top: 14px; }
  .note-actions button { padding: 7px 12px; border: 1px solid var(--line); border-radius: 6px; }
  .note-actions button:disabled { opacity: .5; cursor: default; }
  .mark-open .mark-note { color: var(--text); font-size: 12px; white-space: pre-wrap; }
  .orphan-label { font-size: 10px; color: #b57433; }
  :global(*) { box-sizing: border-box; }
  :global(html, body) { margin: 0; min-width: 760px; min-height: 100%; background: #f5f6f8; color: #20242b; font-family: Inter, "Segoe UI", "Microsoft YaHei", sans-serif; }
  :global(:root) { --text: #242832; --muted: #9299a6; --line: #e9ebef; --panel: #f6f7f9; --accent: #4c72e8; }
  .app-shell { height: 100vh; min-height: 520px; display: flex; flex-direction: column; }
  .topbar { height: 62px; flex: 0 0 62px; background: #fff; border-bottom: 1px solid var(--line); display: flex; align-items: center; justify-content: space-between; padding: 0 22px; }
  .brand, .actions { display: flex; align-items: center; gap: 11px; }.brand { font-weight: 700; letter-spacing: -.2px; }.brand-mark { display: grid; place-items: center; width: 27px; height: 27px; border-radius: 8px; background: #4c72e8; color: white; font-size: 16px; }
  button { font: inherit; cursor: pointer; }.actions button { border: 1px solid var(--line); border-radius: 7px; padding: 7px 12px; font-size: 12px; }.actions button:disabled { opacity: .55; cursor: wait; }.secondary { background: white; color: #505866; }.primary { background: #4c72e8; color: white; border-color: #4c72e8 !important; }.primary span { font-size: 16px; vertical-align: -1px; }
  .workspace { position: relative; flex: 1; min-height: 0; display: grid; grid-template-columns: 224px minmax(320px, 1fr) 250px; }.sidebar { position: relative; z-index: 1; background: #fbfbfc; display: flex; flex-direction: column; min-height: 0; }.left { border-right: 1px solid var(--line); }.right { border-left: 1px solid var(--line); }.section-title { height: 48px; flex: 0 0 48px; display: flex; align-items: center; justify-content: space-between; padding: 0 17px; color: #6f7683; font-size: 11px; font-weight: 700; letter-spacing: .5px; text-transform: uppercase; }.recent-title { border-top: 1px solid var(--line); }.count { padding: 2px 7px; border-radius: 10px; background: #f0f1f4; color: #89909d; font-size: 10px; }.file-list,.recent-list { overflow: auto; padding: 2px 8px; }.file-row-wrap { display: flex; align-items: center; margin: 2px 0; border-radius: 6px; }.file-row-wrap:hover { background: #f1f3f7; }.file-row-wrap.active { background: #edf1ff; color: #345bd0; }.file-row { flex: 1; min-width: 0; display: flex; align-items: center; gap: 9px; padding: 7px 6px 7px 9px; border: 0; border-radius: 6px; background: transparent; text-align: left; color: #5d6471; font-size: 12px; }.file-row:hover { background: transparent; }.close-file { width: 25px; height: 25px; flex: 0 0 25px; margin-right: 4px; padding: 0; border: 0; border-radius: 5px; background: transparent; color: #9299a6; font-size: 17px; opacity: 0; }.file-row-wrap:hover .close-file,.file-row-wrap.active .close-file,.close-file:focus-visible { opacity: 1; }.close-file:hover { background: #e4e8f1; color: #b64e48; }.recent-row { width: 100%; display: flex; align-items: center; gap: 9px; padding: 8px 9px; border: 0; border-radius: 6px; background: transparent; color: #777f8c; text-align: left; font-size: 11px; }.recent-row:hover,.recent-row.active { background: #f0f2f7; }.recent-dot { color: #a1a8b4; font-size: 12px; }.file-icon { width: 21px; height: 21px; display: grid; place-items: center; border-radius: 5px; background: #f0f1f4; color: #737b89; font: 700 9px ui-monospace, monospace; }.file-row-wrap.active .file-icon { background: #dce5ff; color: #4266d4; }.file-name { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .viewer-panel { min-width: 0; min-height: 0; display: flex; flex-direction: column; background: #fff; }.document-bar { min-height: 61px; display: flex; align-items: center; justify-content: space-between; padding: 10px 23px; border-bottom: 1px solid var(--line); }.doc-title { max-width: 70vw; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: #343943; font-size: 13px; font-weight: 600; }.doc-subtitle { max-width: 70vw; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; margin-top: 4px; color: #a1a7b2; font-size: 10px; }.document-content { flex: 1; min-height: 0; overflow: auto; }.mark-toolbar { min-height: 40px; display: flex; align-items: center; gap: 7px; padding: 5px 17px; border-bottom: 1px solid var(--line); color: #8a919e; font-size: 10px; }.mark-toolbar label { display: flex; align-items: center; gap: 5px; margin-left: auto; }.mark-toolbar input { width: 23px; height: 23px; padding: 1px; border: 1px solid var(--line); border-radius: 5px; background: #fff; cursor: pointer; }.toolbar-error { overflow: hidden; max-width: 210px; color: #bf5a52; text-overflow: ellipsis; white-space: nowrap; }.statusbar { height: 27px; flex: 0 0 27px; padding: 0 17px; display: flex; justify-content: space-between; align-items: center; border-top: 1px solid var(--line); color: #9aa1ad; font-size: 10px; }.empty-state { height: 100%; min-height: 260px; display: flex; flex-direction: column; justify-content: center; align-items: center; gap: 12px; padding: 26px; color: #9299a6; text-align: center; font-size: 12px; }.empty-state p { max-width: 340px; margin: 0; line-height: 1.7; }.empty-icon { width: 40px; height: 40px; display: grid; place-items: center; border: 1px solid #e9ebef; border-radius: 12px; color: #8290ad; font-size: 18px; }.spinner { width: 20px; height: 20px; border: 2px solid #e5e9f2; border-top-color: var(--accent); border-radius: 50%; animation: spin .7s linear infinite; }@keyframes spin { to { transform: rotate(360deg); } }
  .marks-list { position: relative; z-index: 5; flex: 1; overflow: auto; padding: 5px 8px; }.mark-card { display: flex; align-items: flex-start; margin: 8px 0; border: 1px solid #efcaca; border-radius: 2px; background: #fff; }.mark-card:hover { border-color: #dc6666; background: #fffafa; }.mark-card.orphan { border-color: #e5b476; background: #fff8f0; }.mark-card.active-note { border-color: #d84343; background: #fff1f1; box-shadow: 0 0 0 1px #d8434322; }.mark-open { min-width: 0; flex: 1; display: flex; flex-direction: column; align-items: flex-start; gap: 6px; padding: 11px 10px; border: 0; background: transparent; text-align: left; }.mark-open:disabled { cursor: default; }.mark-note { color: #303744; font-size: 12px; line-height: 1.55; white-space: pre-wrap; overflow-wrap: anywhere; }.note-actions-inline { display: flex; flex: 0 0 auto; gap: 1px; padding: 3px; }.delete-mark,.edit-mark { width: 26px; height: 26px; padding: 0; border: 0; border-radius: 5px; background: transparent; color: #8f96a2; font-size: 15px; }.delete-mark:hover { color: #c95f57; background: #fff0ef; }.edit-mark:hover { color: #4569d3; background: #edf1ff; }.mark-error { padding: 8px; color: #b85b53; font-size: 10px; line-height: 1.5; }.marks-empty { height: 100%; display: flex; flex-direction: column; justify-content: center; align-items: center; padding: 20px; color: #9aa1ad; text-align: center; }.mark-symbol { width: 34px; height: 34px; display: grid; place-items: center; margin-bottom: 12px; border: 1px solid var(--line); border-radius: 10px; color: #8b96ad; }.marks-empty strong { color: #717886; font-size: 12px; font-weight: 600; }
</style>
```


### `src-tauri/src/lib.rs`

```rust
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::UNIX_EPOCH,
};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

const SUPPORTED_EXTENSIONS: &[&str] = &[
    "txt", "md", "markdown", "pdf", "js", "mjs", "cjs", "ts", "mts", "cts", "tsx", "jsx", "rs",
    "py", "go", "java", "c", "h", "cc", "cpp", "hpp", "html", "htm", "css", "scss", "json", "yaml",
    "yml", "toml", "sh", "bash", "sql", "xml", "vue", "svelte",
];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FileEntry {
    path: String,
    name: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Mark {
    id: String,
    #[serde(rename = "type")]
    mark_type: String,
    format: String,
    color: String,
    note: String,
    #[serde(rename = "createdAt")]
    created_at: u64,
    #[serde(rename = "updatedAt")]
    updated_at: u64,
    anchor: serde_json::Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    orphan: Option<bool>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sidecar {
    version: u32,
    file: String,
    file_size: u64,
    mtime: u64,
    marks: Vec<Mark>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct FileInfo {
    file_size: u64,
    mtime: u64,
}

fn file_info(path: &Path) -> Result<FileInfo, String> {
    let metadata = fs::metadata(path).map_err(|error| error.to_string())?;
    let mtime = metadata
        .modified()
        .map_err(|error| error.to_string())?
        .duration_since(UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_millis() as u64;
    Ok(FileInfo {
        file_size: metadata.len(),
        mtime,
    })
}

impl Sidecar {
    fn for_source(source_path: &Path, marks: Vec<Mark>) -> Result<Self, String> {
        let info = file_info(source_path)?;
        let file = source_path
            .file_name()
            .ok_or_else(|| "Source path has no filename".to_string())?
            .to_string_lossy()
            .into_owned();
        Ok(Self {
            version: 1,
            file,
            file_size: info.file_size,
            mtime: info.mtime,
            marks,
        })
    }
}

fn sidecar_path(source_path: &Path) -> Result<PathBuf, String> {
    let file_name = source_path
        .file_name()
        .ok_or_else(|| "Source path has no filename".to_string())?;
    let mut sidecar_name = file_name.to_os_string();
    sidecar_name.push(".marks.json");
    Ok(source_path.with_file_name(sidecar_name))
}

fn read_sidecar_for(source_path: &Path) -> Result<Option<Sidecar>, String> {
    let path = sidecar_path(source_path)?;
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|error| format!("Invalid sidecar JSON: {error}")),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

fn write_sidecar_for(source_path: &Path, marks: Vec<Mark>) -> Result<Sidecar, String> {
    let sidecar = Sidecar::for_source(source_path, marks)?;
    let target = sidecar_path(source_path)?;
    let parent = target
        .parent()
        .ok_or_else(|| "Sidecar has no parent directory".to_string())?;
    let file_name = target
        .file_name()
        .ok_or_else(|| "Sidecar has no filename".to_string())?
        .to_string_lossy();
    let temp = parent.join(format!(
        ".{file_name}.{}.{}.tmp",
        std::process::id(),
        TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
            .map_err(|error| error.to_string())?;
        serde_json::to_writer_pretty(&mut file, &sidecar).map_err(|error| error.to_string())?;
        file.write_all(b"\n").map_err(|error| error.to_string())?;
        file.sync_all().map_err(|error| error.to_string())?;
        drop(file);
        replace_file(&temp, &target).map_err(|error| error.to_string())?;
        if let Ok(directory) = File::open(parent) {
            let _ = directory.sync_all();
        }
        Ok(sidecar)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

#[cfg(not(windows))]
fn replace_file(temp: &Path, target: &Path) -> std::io::Result<()> {
    fs::rename(temp, target)
}

#[cfg(windows)]
fn replace_file(temp: &Path, target: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
    };
    let temp: Vec<u16> = temp.as_os_str().encode_wide().chain(Some(0)).collect();
    let target: Vec<u16> = target.as_os_str().encode_wide().chain(Some(0)).collect();
    let result = unsafe {
        MoveFileExW(
            temp.as_ptr(),
            target.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if result == 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    }
}

#[tauri::command]
fn read_sidecar(source_path: String) -> Result<Option<Sidecar>, String> {
    read_sidecar_for(Path::new(&source_path))
}

#[tauri::command]
fn write_sidecar(source_path: String, sidecar: Sidecar) -> Result<Sidecar, String> {
    if sidecar.version != 1 {
        return Err("Unsupported sidecar version".into());
    }
    write_sidecar_for(Path::new(&source_path), sidecar.marks)
}

#[tauri::command]
fn read_text_file(path: String) -> Result<String, String> {
    fs::read_to_string(path).map_err(|error| error.to_string())
}

#[tauri::command]
fn read_file_bytes(path: String) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|error| error.to_string())
}

#[tauri::command]
fn get_file_info(path: String) -> Result<FileInfo, String> {
    file_info(Path::new(&path))
}

#[tauri::command]
fn read_file_range(path: String, offset: u64, length: usize) -> Result<Vec<u8>, String> {
    read_file_range_from(Path::new(&path), offset, length)
}

fn read_file_range_from(path: &Path, offset: u64, length: usize) -> Result<Vec<u8>, String> {
    const MAX_RANGE_LENGTH: usize = 1024 * 1024;
    if length > MAX_RANGE_LENGTH {
        return Err("File range request exceeds 1 MiB".into());
    }
    let info = file_info(path)?;
    if offset >= info.file_size || length == 0 {
        return Ok(Vec::new());
    }
    let length = length.min((info.file_size - offset) as usize);
    let mut file = File::open(path).map_err(|error| error.to_string())?;
    file.seek(SeekFrom::Start(offset))
        .map_err(|error| error.to_string())?;
    let mut bytes = vec![0; length];
    file.read_exact(&mut bytes)
        .map_err(|error| error.to_string())?;
    Ok(bytes)
}

#[tauri::command]
fn list_supported_files(path: String) -> Result<Vec<FileEntry>, String> {
    let directory = Path::new(&path);
    let entries = fs::read_dir(directory).map_err(|error| error.to_string())?;
    let mut files = Vec::new();

    for entry in entries {
        let entry = entry.map_err(|error| error.to_string())?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let supported = path
            .extension()
            .and_then(|extension| extension.to_str())
            .map(|extension| {
                SUPPORTED_EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str())
            })
            .unwrap_or(false);
        if supported {
            let name = entry.file_name().to_string_lossy().into_owned();
            files.push(FileEntry {
                path: path.to_string_lossy().into_owned(),
                name,
            });
        }
    }
    files.sort_by(|left, right| left.name.to_lowercase().cmp(&right.name.to_lowercase()));
    Ok(files)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            read_text_file,
            read_file_bytes,
            get_file_info,
            read_file_range,
            list_supported_files,
            read_sidecar,
            write_sidecar
        ])
        .run(tauri::generate_context!())
        .expect("error while running LightMark");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supported_extensions_include_stage_one_formats_only() {
        assert!(SUPPORTED_EXTENSIONS.contains(&"txt"));
        assert!(SUPPORTED_EXTENSIONS.contains(&"md"));
        assert!(SUPPORTED_EXTENSIONS.contains(&"rs"));
        assert!(SUPPORTED_EXTENSIONS.contains(&"pdf"));
        assert!(!SUPPORTED_EXTENSIONS.contains(&"docx"));
    }

    #[test]
    fn sidecar_path_appends_to_the_full_original_filename() {
        assert_eq!(
            sidecar_path(Path::new("folder/report.md")).unwrap(),
            PathBuf::from("folder/report.md.marks.json")
        );
    }

    #[test]
    fn sidecar_write_replaces_existing_json_atomically() {
        let directory = std::env::temp_dir().join(format!(
            "lightmark-test-{}-{}",
            std::process::id(),
            TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&directory).unwrap();
        let source = directory.join("a.txt");
        fs::write(&source, "read only").unwrap();
        let first = write_sidecar_for(&source, Vec::new()).unwrap();
        assert_eq!(first.file, "a.txt");
        let second = write_sidecar_for(&source, Vec::new()).unwrap();
        assert_eq!(second.file_size, 9);
        let read_back = read_sidecar_for(&source).unwrap().unwrap();
        assert_eq!(read_back.version, 1);
        assert!(read_back.marks.is_empty());
        assert_eq!(fs::read_to_string(source).unwrap(), "read only");
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn sidecar_roundtrips_pdf_anchor_shape_without_modifying_the_pdf() {
        let directory = std::env::temp_dir().join(format!(
            "lightmark-pdf-test-{}-{}",
            std::process::id(),
            TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&directory).unwrap();
        let source = directory.join("sample.pdf");
        let source_bytes = b"fake read-only pdf bytes";
        fs::write(&source, source_bytes).unwrap();
        let anchor = serde_json::json!({
            "page": 2,
            "rects": [{"x": 10.0, "y": 20.0, "width": 30.0, "height": 8.0}],
            "textQuote": "selected text",
            "prefix": "before ",
            "suffix": " after"
        });
        let mark = Mark {
            id: "pdf-mark".into(),
            mark_type: "highlight".into(),
            format: "pdf".into(),
            color: "#ffe58f".into(),
            note: String::new(),
            created_at: 1,
            updated_at: 1,
            anchor: anchor.clone(),
            orphan: None,
        };
        write_sidecar_for(&source, vec![mark]).unwrap();
        let read_back = read_sidecar_for(&source).unwrap().unwrap();
        assert_eq!(read_back.marks[0].anchor, anchor);
        assert_eq!(fs::read(&source).unwrap(), source_bytes);
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn pdf_range_reads_only_requested_bytes_and_clamps_at_eof() {
        let directory = std::env::temp_dir().join(format!(
            "lightmark-range-test-{}-{}",
            std::process::id(),
            TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&directory).unwrap();
        let source = directory.join("large.pdf");
        fs::write(&source, b"0123456789").unwrap();
        assert_eq!(read_file_range_from(&source, 3, 4).unwrap(), b"3456");
        assert_eq!(read_file_range_from(&source, 8, 8).unwrap(), b"89");
        assert!(read_file_range_from(&source, 0, 1024 * 1024 + 1).is_err());
        assert_eq!(fs::read(&source).unwrap(), b"0123456789");
        let _ = fs::remove_dir_all(directory);
    }
}
```


## Worker and range configuration

```ts
const [pdfjs, worker] = await Promise.all([
  import("pdfjs-dist"),
  import("pdfjs-dist/build/pdf.worker.min.mjs?url"),
]);
pdfjs.GlobalWorkerOptions.workerSrc = worker.default;
const initialData = await invoke("read_file_range", { path, offset: 0, length: 64 * 1024 });
const range = new LocalFileRangeTransport(fileSize, initialData, false);
const task = pdfjs.getDocument({
  range,
  rangeChunkSize: 64 * 1024,
  cMapUrl: `${base}pdfjs/cmaps/`,
  cMapPacked: true,
  standardFontDataUrl: `${base}pdfjs/standard_fonts/`,
  useWorkerFetch: false,
  isEvalSupported: false,
  disableAutoFetch: true,
  disableStream: true,
});
```

## Acceptance steps

1. `npm ls pdfjs-dist --depth=0` should report the pinned 6.5.438 package.
2. Run `npm run check`, `npm test`, `cargo fmt --manifest-path src-tauri/Cargo.toml -- --check`, and `cargo test --manifest-path src-tauri/Cargo.toml`.
3. Run `npm run tauri dev`; open a PDF and confirm pages render near the viewport as you scroll.
4. Select text and add a highlight/comment. Confirm the sidecar stores page, PDF-coordinate rectangles, quote, and context; reopen the PDF and confirm marks return.
5. Click a comment and confirm page navigation and the brief highlight flash. Resize the window and confirm overlays remain aligned.
6. Change PDF size or mtime and reopen; the old PDF marks should appear orphaned.
7. Open a multi-page PDF and check that only nearby canvas elements have nonzero dimensions; scroll to the final page and confirm it then renders.
8. `npm run tauri build`. Verified Windows outputs: MSI 3.63 MiB and NSIS 3.11 MiB. The PDF.js core and worker URL appear in dynamic imports, not the initial preload. CMap/font assets total 1.87 MiB; worker asset is about 1.27 MB raw.

## Verification notes and limits

A generated 2.1 MiB, 10-page PDF transferred about 68 KiB initially, rendered two canvases at first, and rendered page 10 after scrolling. A local 36 KiB, 6-page PDF also opened. The browser tests use mocked Tauri IPC; the Rust range command has unit tests and the Windows Tauri release package builds. The user's exact problematic PDF was not available to reproduce, so that file still needs a final check. Range loading avoids the slow whole-file JSON/IPC copy; PDFs with complex cross-reference/font structures may request more chunks while parsing.
