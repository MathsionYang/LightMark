import assert from "node:assert/strict";
import test from "node:test";
import { createTextAnchor, resolveTextAnchor, uniqueMarkdownRange, uniqueSourceRange } from "./anchor.ts";

test("creates a text anchor with offsets, quote, context, and a stable hash", async () => {
  const anchor = await createTextAnchor("alpha beta gamma", 6, 10);
  assert.equal(anchor.start, 6);
  assert.equal(anchor.end, 10);
  assert.equal(anchor.textQuote, "beta");
  assert.equal(anchor.prefix, "alpha ");
  assert.equal(anchor.suffix, " gamma");
  assert.match(anchor.textHash, /^sha256:[a-f0-9]{64}$/);
});

test("relocates a quote after preceding text changes when context identifies one match", async () => {
  const anchor = await createTextAnchor("before: needle :after", 8, 14);
  const resolved = await resolveTextAnchor("added text before: needle :after", anchor);
  assert.deepEqual(resolved, { start: 19, end: 25, orphan: false });
});

test("marks anchors orphaned when their quote is edited or duplicate matches are ambiguous", async () => {
  const anchor = await createTextAnchor("one target two", 4, 10);
  assert.equal((await resolveTextAnchor("one changed two", anchor)).orphan, true);
  const duplicate = await createTextAnchor("x target y", 2, 8);
  assert.equal((await resolveTextAnchor("target and target", duplicate)).orphan, true);
});

test("maps markdown selections only when the quote occurs once in source", () => {
  const source = "# Header\n\nA *unique phrase* here.";
  assert.deepEqual(uniqueMarkdownRange(source, "unique phrase"), { start: 13, end: 26 });
  assert.equal(uniqueMarkdownRange("same and same", "same"), null);
  assert.equal(uniqueMarkdownRange(source, "not present"), null);
});

test("maps a selected quote to its unique source occurrence and rejects ambiguous text", () => {
  assert.deepEqual(uniqueSourceRange("prefix selected phrase suffix", "selected phrase"), { start: 7, end: 22 });
  assert.equal(uniqueSourceRange("same phrase and same phrase", "same phrase"), null);
  assert.equal(uniqueSourceRange("source text", "missing"), null);
});
