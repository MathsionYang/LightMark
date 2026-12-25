import assert from "node:assert/strict";
import test from "node:test";
import { readFileRangeInChunks } from "./pdfRange.ts";

test("reads large PDF ranges in bounded chunks and preserves their bytes", async () => {
  const requestedStart = 420;
  const source = Uint8Array.from({ length: 2 * 1024 * 1024 + 17 }, (_, index) => index % 251);
  const requests = [];

  const result = await readFileRangeInChunks(
    requestedStart,
    requestedStart + source.length,
    async (offset, length) => {
      requests.push({ offset, length });
      const chunkStart = offset - requestedStart;
      return Array.from(source.subarray(chunkStart, chunkStart + length));
    },
  );

  assert.deepEqual(requests, [
    { offset: requestedStart, length: 1024 * 1024 },
    { offset: requestedStart + 1024 * 1024, length: 1024 * 1024 },
    { offset: requestedStart + 2 * 1024 * 1024, length: 17 },
  ]);
  assert.deepEqual(result, source);
});
