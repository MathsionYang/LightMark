import assert from "node:assert/strict";
import test from "node:test";
import { createPdfAnchor, createPdfRegionAnchor, pageHasSelectableText, pdfRectToViewportCoordinates, rectToPdfCoordinates, validatePdfAnchor } from "./pdfAnchor.ts";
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

test("keeps scanned-page region anchors valid without a text layer", () => {
  const anchor = createPdfRegionAnchor(3, [{ x: 10, y: 20, width: 100, height: 80 }]);

  assert.equal(anchor.selectionType, "region");
  assert.equal(validatePdfAnchor(anchor, null), true);
  assert.equal(validatePdfAnchor({ ...anchor, rects: [] }, null), false);
});

test("marks PDF anchors orphan when the PDF file fingerprint changes", () => {
  const marks = [
    { id: "pdf-1", format: "pdf", orphan: false, anchor: { page: 1, rects: [{ x: 1, y: 2, width: 3, height: 4 }], textQuote: "quote", prefix: "", suffix: "" } },
    { id: "text-1", format: "text", orphan: false, anchor: {} },
  ];
  assert.deepEqual(updatePdfFileOrphans(marks, true).map((mark) => mark.orphan), [false, false]);
  assert.deepEqual(updatePdfFileOrphans(marks, false).map((mark) => mark.orphan), [true, false]);
});

test("detects scanned pages that have no selectable text layer", () => {
  assert.equal(pageHasSelectableText("  "), false);
  assert.equal(pageHasSelectableText(null), false);
  assert.equal(pageHasSelectableText("recognized PDF text"), true);
});
