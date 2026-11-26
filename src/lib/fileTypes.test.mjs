import assert from "node:assert/strict";
import test from "node:test";
import { getFileType } from "./fileTypes.ts";

test("routes supported text, markdown, and code extensions case-insensitively", () => {
  assert.equal(getFileType("notes.TXT"), "text");
  assert.equal(getFileType("README.markdown"), "markdown");
  assert.equal(getFileType("src/main.rs"), "code");
  assert.equal(getFileType("types.d.ts"), "code");
  assert.equal(getFileType("scans/manual.PDF"), "pdf");
  assert.equal(getFileType("letters/brief.DOCX"), "docx");
  assert.equal(getFileType("letters/legacy.DOC"), "doc");
});

test("returns unsupported for unknown extensions and extensionless files", () => {
  assert.equal(getFileType("archive.bin"), "unsupported");
  assert.equal(getFileType("LICENSE"), "unsupported");
});
