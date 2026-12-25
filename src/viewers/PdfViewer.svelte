<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import type { Mark, PdfAnchor, PdfRect } from "../marks/types";
  import { createPdfAnchor, createPdfRegionAnchor, pdfRectToViewportCoordinates, rectToPdfCoordinates, validatePdfAnchor } from "../marks/pdfAnchor";
  import { readFileRangeInChunks } from "../lib/pdfRange";
  import { translate, type Language } from "../lib/i18n";

  type Viewport = { width: number; height: number; scale: number; convertToPdfPoint(x: number, y: number): number[]; convertToViewportPoint(x: number, y: number): number[] };
  type PdfPage = { getViewport(options: { scale: number }): Viewport; getTextContent(): Promise<unknown>; render(options: { canvas: HTMLCanvasElement; canvasContext: CanvasRenderingContext2D; viewport: Viewport; transform?: number[] }): { promise: Promise<void>; cancel(): void } };
  type PdfDocument = { numPages: number; getPage(page: number): Promise<PdfPage> };
  type RangeTransport = { requestDataRange(begin: number, end: number): void; onDataRange(begin: number, chunk: Uint8Array | null): void; abort(): void };
  type PdfModule = { GlobalWorkerOptions: { workerSrc: string }; PDFDataRangeTransport: new (length: number, initialData: Uint8Array | null, progressiveDone?: boolean) => RangeTransport; getDocument(options: Record<string, unknown>): { promise: Promise<PdfDocument>; destroy(): Promise<void> }; setLayerDimensions(element: HTMLDivElement, viewport: Viewport, mustFlip?: boolean, mustRotate?: boolean): void; TextLayer: new (options: { textContentSource: unknown; container: HTMLElement; viewport: Viewport }) => { render(): Promise<void>; cancel(): void } };
  type PdfSelection = { anchor: PdfAnchor; quote: string };
  type RegionSelection = { page: number; left: number; top: number; width: number; height: number };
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
        void readFileRangeInChunks(begin, end, (offset, length) =>
          invoke<number[]>("read_file_range", { path, offset, length }),
        )
          .then((chunk) => { if (!this.cancelled) this.onDataRange(begin, chunk); })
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

  let { path, fileSize, marks, activeNoteId, language = "zh", fileUnchanged, jumpRequest, scrollRoot, pageCount = $bindable(0), zoom = $bindable(1), regionMode = $bindable(false), onSelection, onTextSelection, onRegionSelection, onAnchorValidation, onViewerError }: {
    path: string; fileSize: number; marks: Mark[]; activeNoteId: string | null; fileUnchanged: boolean;
    language?: Language;
    jumpRequest: { page: number; token: number } | null; scrollRoot: HTMLElement;
    pageCount?: number; zoom?: number;
    regionMode?: boolean;
    onSelection: (selection: PdfSelection | null, quote: string) => void;
    onTextSelection: (selection: PdfSelection, position: { x: number; y: number }) => void;
    onRegionSelection: (selection: PdfSelection, position: { x: number; y: number }) => void;
    onAnchorValidation: (id: string, valid: boolean) => void; onViewerError: (message: string) => void;
  } = $props();

  let pdf = $state<PdfDocument | null>(null);
  let loading = $state(true);
  let renderedPages = $state<Record<number, boolean>>({});
  let pageSizes = $state<{ width: number; height: number }[]>([]);
  let basePageWidth = $state(612);
  let basePageHeight = $state(792);
  let pageScale = $state(1);
  let pageViewports: Record<number, { viewport: Viewport; pageText: string }> = {};
  let errorMessage = $state("");
  let regionDraft = $state<RegionSelection | null>(null);
  let regionDrag: { page: number; pointerId: number; startX: number; startY: number; bounds: DOMRect } | null = null;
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
          (error) => onViewerError(translate(language, "pdfReadFailed", { error: String(error) })),
        );
        loadingTask = module.getDocument({ range: rangeTransport, rangeChunkSize: chunkSize, cMapUrl: base + "cmaps/", cMapPacked: true, standardFontDataUrl: base + "standard_fonts/", useWorkerFetch: false, isEvalSupported: false, disableAutoFetch: true, disableStream: true });
        const document = await loadingTask.promise;
        if (currentGeneration !== generation) { await loadingTask.destroy(); return; }
        pdf = document;
        pageCount = document.numPages;
        const firstPage = await document.getPage(1);
        const firstViewport = firstPage.getViewport({ scale: 1 });
        basePageWidth = firstViewport.width; basePageHeight = firstViewport.height;
        pageScale = scaleForZoom();
        pageSizes = Array.from({ length: document.numPages }, () => ({ width: basePageWidth, height: basePageHeight }));
        loading = false;
        requestAnimationFrame(updateVisiblePages);
        if (fileUnchanged) void validateAnchors(document, currentGeneration);
        else for (const mark of pdfMarks) onAnchorValidation(mark.id, false);
      } catch (error) {
        if (currentGeneration !== generation) return;
        loading = false; errorMessage = translate(language, "pdfOpenFailed", { error: String(error) }); onViewerError(errorMessage);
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
    const currentZoom = zoom;
    const width = basePageWidth;
    if (!width || !pageCount) return;
    const nextScale = scaleForZoom(currentZoom);
    if (Math.abs(nextScale - pageScale) < 0.02) return;
    pageScale = nextScale;
    const activePages = Object.keys(renderedPages).filter((page) => renderedPages[Number(page)]).map(Number);
    for (const page of activePages) releasePage(page);
    for (const page of activePages) void renderPage(page);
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
      const nextScale = scaleForZoom();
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

  function scaleForZoom(multiplier = zoom) {
    return Math.max(0.35, Math.min(2.9, ((scrollRoot.clientWidth - 56) / basePageWidth) * multiplier));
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
      pdfModule.setLayerDimensions(textContainer as HTMLDivElement, viewport, true, false);
      const textLayer = new pdfModule.TextLayer({ textContentSource: textContent, container: textContainer, viewport });
      textLayers.set(pageNumber, textLayer); await textLayer.render();
      if (currentGeneration !== generation) return;
      const pageText = textContainer.textContent ?? "";
      pageViewports = { ...pageViewports, [pageNumber]: { viewport, pageText } };
      renderedPages = { ...renderedPages, [pageNumber]: true };
      for (const mark of pdfMarks.filter((item) => (item.anchor as PdfAnchor).page === pageNumber)) onAnchorValidation(mark.id, validatePdfAnchor(mark.anchor as PdfAnchor, pageText));
      requestAnimationFrame(updateVisiblePages);
    } catch (error) {
      if (currentGeneration === generation && !(error instanceof Error && error.name === "RenderingCancelledException")) errorMessage = translate(language, "pdfRenderFailed", { page: pageNumber, error: String(error) });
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

  function regionPoint(event: PointerEvent, bounds: DOMRect) {
    return {
      x: Math.max(0, Math.min(bounds.width, event.clientX - bounds.left)),
      y: Math.max(0, Math.min(bounds.height, event.clientY - bounds.top)),
    };
  }

  function updateRegionDraft(event: PointerEvent) {
    if (!regionDrag || event.pointerId !== regionDrag.pointerId) return null;
    const point = regionPoint(event, regionDrag.bounds);
    const left = Math.min(regionDrag.startX, point.x);
    const top = Math.min(regionDrag.startY, point.y);
    const rect = {
      page: regionDrag.page,
      left,
      top,
      width: Math.abs(point.x - regionDrag.startX),
      height: Math.abs(point.y - regionDrag.startY),
    };
    regionDraft = rect;
    return rect;
  }

  function beginRegionSelection(event: PointerEvent, page: number) {
    if (!regionMode || event.button !== 0 || !pageViewports[page]) return;
    event.preventDefault();
    event.stopPropagation();
    window.getSelection()?.removeAllRanges();
    const bounds = (event.currentTarget as HTMLElement).getBoundingClientRect();
    const point = regionPoint(event, bounds);
    regionDrag = { page, pointerId: event.pointerId, startX: point.x, startY: point.y, bounds };
    regionDraft = { page, left: point.x, top: point.y, width: 0, height: 0 };
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  }

  function moveRegionSelection(event: PointerEvent) {
    if (!regionDrag || event.pointerId !== regionDrag.pointerId) return;
    event.preventDefault();
    updateRegionDraft(event);
  }

  function finishRegionSelection(event: PointerEvent) {
    if (!regionDrag || event.pointerId !== regionDrag.pointerId) return;
    event.preventDefault();
    event.stopPropagation();
    const drag = regionDrag;
    const rect = updateRegionDraft(event);
    regionDrag = null;
    if (!rect || rect.width < 6 || rect.height < 6) {
      regionDraft = null;
      onSelection(null, "");
      return;
    }
    const view = pageViewports[drag.page];
    if (!view) return;
    const pdfRect = rectToPdfCoordinates(view.viewport, drag.bounds, {
      left: drag.bounds.left + rect.left,
      top: drag.bounds.top + rect.top,
      right: drag.bounds.left + rect.left + rect.width,
      bottom: drag.bounds.top + rect.top + rect.height,
    });
    onRegionSelection(
      { anchor: createPdfRegionAnchor(drag.page, [pdfRect]), quote: `第 ${drag.page} 页框选区域` },
      { x: event.clientX, y: event.clientY },
    );
    regionMode = false;
    regionDraft = null;
  }

  function cancelRegionSelection(event: PointerEvent) {
    if (!regionDrag || event.pointerId !== regionDrag.pointerId) return;
    regionDrag = null;
    regionDraft = null;
  }

  function mappedTextSelection(pageNumber: number): { selection: PdfSelection; position: { x: number; y: number } } | null {
    const selection = window.getSelection();
    if (!selection || selection.isCollapsed || selection.rangeCount === 0) return null;
    const range = selection.getRangeAt(0);
    const startPage = range.startContainer.parentElement?.closest<HTMLElement>("[data-page-number]");
    const endPage = range.endContainer.parentElement?.closest<HTMLElement>("[data-page-number]");
    const quote = range.toString();
    const view = pageViewports[pageNumber];
    const stack = scrollRoot.querySelector<HTMLElement>(`[data-page-number="${pageNumber}"] .pdf-page-stack`);
    if (!quote || !view || !stack || startPage !== endPage) return null;
    const pageBounds = stack.getBoundingClientRect();
    const rects: PdfRect[] = Array.from(range.getClientRects()).filter((rect) => rect.width > 0 && rect.height > 0).map((rect) => rectToPdfCoordinates(view.viewport, pageBounds, rect));
    const textLayer = stack.querySelector<HTMLElement>(".textLayer");
    let startOffset = -1;
    if (textLayer && textLayer.contains(range.startContainer)) {
      const before = document.createRange(); before.selectNodeContents(textLayer); before.setEnd(range.startContainer, range.startOffset); startOffset = before.toString().length;
    }
    const bounds = range.getBoundingClientRect();
    return {
      selection: { anchor: createPdfAnchor(pageNumber, rects, quote, view.pageText, startOffset < 0 ? undefined : startOffset), quote },
      position: { x: bounds.left + bounds.width / 2, y: bounds.top },
    };
  }

  function textSelected(event: MouseEvent) {
    if (regionMode) return;
    const page = (event.target as HTMLElement).closest<HTMLElement>("[data-page-number]");
    if (!page) return;
    const mapped = mappedTextSelection(Number(page.dataset.pageNumber));
    if (!mapped) return;
    onSelection(mapped.selection, mapped.selection.quote);
    onTextSelection(mapped.selection, mapped.position);
  }

  function contextMenu(event: MouseEvent, pageNumber: number) {
    event.preventDefault();
    if (regionMode) {
      onSelection(null, "");
      return;
    }
    const mapped = mappedTextSelection(pageNumber);
    if (!mapped) {
      onSelection(null, window.getSelection()?.toString() ?? "");
      return;
    }
    onSelection(mapped.selection, mapped.selection.quote);
  }
</script>

<svelte:window onmouseup={textSelected} />

<div class="pdf-viewer">
  {#if loading}<div class="pdf-state">{translate(language, "pdfOpening")}</div>
  {:else if errorMessage}<div class="pdf-state pdf-error">{errorMessage}</div>
  {:else if pdf}
    <div class="pdf-pages" role="region" aria-label={translate(language, "pdfPages")} oncontextmenu={(event) => { const page = (event.target as HTMLElement).closest<HTMLElement>("[data-page-number]"); contextMenu(event, Number(page?.dataset.pageNumber ?? 1)); }}>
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
            {#if regionDraft?.page === pageNumber}
              <div class="pdf-region-selection" style="left:{regionDraft.left}px;top:{regionDraft.top}px;width:{regionDraft.width}px;height:{regionDraft.height}px"></div>
            {/if}
            <div
              role="presentation"
              class="pdf-selection-layer"
              class:active={regionMode}
              onpointerdown={(event) => beginRegionSelection(event, pageNumber)}
              onpointermove={moveRegionSelection}
              onpointerup={finishRegionSelection}
              onpointercancel={cancelRegionSelection}
            ></div>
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
  .pdf-pages { padding: 18px 12px 32px; }
  .pdf-page { position: relative; width: 100%; display: flex; justify-content: center; margin: 0 auto 22px; }
  .pdf-page-stack { position: relative; flex: 0 0 auto; overflow: hidden; background: white; box-shadow: 0 2px 10px #18202b1a; }
  .pdf-canvas { position: absolute; inset: 0; display: block; }
  .textLayer { position: absolute; inset: 0; overflow: hidden; color-scheme: only light; text-align: initial; line-height: 1; letter-spacing: normal; word-spacing: normal; text-size-adjust: none; -webkit-text-size-adjust: none; forced-color-adjust: none; transform-origin: 0 0; user-select: text; }
  .textLayer :global(:is(span, br)) { position: absolute; color: transparent; white-space: pre; cursor: text; transform-origin: 0 0; user-select: text; }
  .textLayer :global(::selection) { background: color-mix(in srgb, AccentColor, transparent 50%); color: transparent; }
  .textLayer :global(::-moz-selection) { background: color-mix(in srgb, AccentColor, transparent 50%); color: transparent; }
  @media (forced-colors: active) { .textLayer :global(::selection), .textLayer :global(::-moz-selection) { background: transparent; color: transparent; } }
  .textLayer :global(> :not(.markedContent)), .textLayer :global(.markedContent span:not(.markedContent)) { z-index: 1; font-size: calc(var(--text-scale-factor) * var(--font-height)); transform: rotate(var(--rotate)) scaleX(var(--scale-x)) scale(var(--min-font-size-inv)); }
  .textLayer :global(.markedContent) { display: contents; }
  .pdf-overlay { position: absolute; inset: 0; z-index: 2; pointer-events: none; }
  .pdf-selection-layer { position: absolute; inset: 0; z-index: 3; pointer-events: none; }
  .pdf-selection-layer.active { pointer-events: auto; cursor: crosshair; touch-action: none; user-select: none; }
  .pdf-region-selection { position: absolute; z-index: 4; border: 2px solid #4773e6; border-radius: 2px; background: #4773e633; pointer-events: none; }
  .pdf-mark { position: absolute; border-radius: 2px; background: color-mix(in srgb, var(--pdf-mark-color) 54%, transparent); }
  .pdf-note { border-bottom: 2px solid var(--pdf-mark-color); background: color-mix(in srgb, var(--pdf-mark-color) 22%, transparent); }
  .pdf-flash { animation: pdf-flash 1.6s ease-out 2; }
  @keyframes pdf-flash { 0%,100% { filter: none; } 30% { filter: saturate(1.8) brightness(.9); outline: 2px solid var(--pdf-mark-color); } }
  .pdf-page-number { position: absolute; right: 8px; bottom: 4px; color: #979eaa; font-size: 10px; }
  .pdf-state { padding: 38px 20px; color: #818894; text-align: center; font-size: 12px; }
  .pdf-error,.pdf-inline-error { color: #b85b53; }
  .pdf-inline-error { padding: 5px 14px; font-size: 10px; }
  :global([data-theme="dark"]) .pdf-viewer { background: var(--panel); }
  :global([data-theme="dark"]) .pdf-page-number,
  :global([data-theme="dark"]) .pdf-state { color: var(--muted); }
  :global([data-theme="dark"]) .pdf-error,
  :global([data-theme="dark"]) .pdf-inline-error { color: var(--danger); }
</style>
