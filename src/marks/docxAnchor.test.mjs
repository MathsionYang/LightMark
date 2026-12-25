import assert from "node:assert/strict";
import test from "node:test";
import { createDocxAnchor, resolveDocxAnchor } from "./docxAnchor.ts";

test("creates a DOCX fingerprint from quote and nearby context", () => {
  const anchor = createDocxAnchor("before selected words after", 7, 21);
  assert.deepEqual(anchor, {
    textQuote: "selected words",
    prefix: "before ",
    suffix: " after",
  });
});

test("relocates a DOCX quote when its surrounding context remains unique", () => {
  const anchor = createDocxAnchor("first target end", 6, 12);
  assert.deepEqual(resolveDocxAnchor("intro first target end", anchor), {
    start: 12,
    end: 18,
    orphan: false,
  });
});

test("uses DOCX context to disambiguate repeated quotes and marks changed quotes orphaned", () => {
  const anchor = createDocxAnchor("left word right", 5, 9);
  assert.equal(resolveDocxAnchor("left word right; other word elsewhere", anchor).orphan, false);
  assert.equal(resolveDocxAnchor("left changed right", anchor).orphan, true);
});

test("keeps a unique DOCX quote when the renderer changes its surrounding text", () => {
  const anchor = createDocxAnchor("left word right", 5, 9);
  assert.deepEqual(resolveDocxAnchor("new paragraph boundary word changed", anchor), {
    start: 23,
    end: 27,
    orphan: false,
  });
});
