import assert from "node:assert/strict";
import test from "node:test";
import { updateNoteMark, visibleNotes } from "./store.ts";

test("right panel note entries exclude highlights", () => {
  const marks = [
    { id: "h1", type: "highlight", note: "" },
    { id: "n1", type: "note", note: "Remember this" },
    { id: "h2", type: "highlight", note: "" },
    { id: "n2", type: "note", note: "Second comment" },
  ];
  assert.deepEqual(visibleNotes(marks).map((mark) => mark.note), ["Remember this", "Second comment"]);
});

test("editing a note preserves its text anchor and refreshes its timestamp", () => {
  const mark = {
    id: "note-1", type: "note", format: "text", color: "#ff9999", note: "old", createdAt: 10,
    updatedAt: 11, anchor: { start: 5, end: 9, textQuote: "word", prefix: "a ", suffix: " b", textHash: "hash" },
  };
  const updated = updateNoteMark(mark, "  revised comment  ", 42);
  assert.equal(updated.note, "revised comment");
  assert.equal(updated.updatedAt, 42);
  assert.equal(updated.createdAt, 10);
  assert.strictEqual(updated.anchor, mark.anchor);
});
