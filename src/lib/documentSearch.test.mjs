import assert from "node:assert/strict";
import test from "node:test";
import { findTextMatches } from "./documentSearch.ts";

test("finds repeated case-insensitive document terms at source offsets", () => {
  assert.deepEqual(findTextMatches("Alpha a+b ALPHA", "alpha"), [
    { start: 0, end: 5 },
    { start: 10, end: 15 },
  ]);
});

test("treats search terms as literal text and supports CJK keywords", () => {
  assert.deepEqual(findTextMatches("计算平台：轨道计算平台", "计算平台"), [
    { start: 0, end: 4 },
    { start: 7, end: 11 },
  ]);
  assert.deepEqual(findTextMatches("a+b aab", "a+b"), [{ start: 0, end: 3 }]);
});

test("returns no matches for an empty query", () => {
  assert.deepEqual(findTextMatches("searchable document", "   "), []);
});
