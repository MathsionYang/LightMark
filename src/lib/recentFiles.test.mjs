import assert from "node:assert/strict";
import test from "node:test";
import { addRecentFile, removeRecentFiles } from "./recentFiles.ts";

test("moves reopened files to the front and keeps each path once", () => {
  assert.deepEqual(addRecentFile(["a", "b", "c"], "b"), ["b", "a", "c"]);
});

test("limits the recent file list to eight entries", () => {
  const paths = Array.from({ length: 10 }, (_, index) => `file-${index}`);
  assert.deepEqual(addRecentFile(paths, "new-file"), ["new-file", ...paths.slice(0, 7)]);
});

test("removes selected recent files without changing the remaining order", () => {
  assert.deepEqual(removeRecentFiles(["a", "b", "c", "d"], ["B", "d"]), ["a", "c"]);
});
