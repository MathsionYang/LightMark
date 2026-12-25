
const MAX_RANGE_LENGTH = 1024 * 1024;

export async function readFileRangeInChunks(
  begin: number,
  end: number,
  readChunk: (offset: number, length: number) => Promise<number[]>,
): Promise<Uint8Array> {
  if (!Number.isSafeInteger(begin) || !Number.isSafeInteger(end) || begin < 0 || end < begin) {
    throw new RangeError("Invalid file range.");
  }

  const data = new Uint8Array(end - begin);
  for (let offset = begin; offset < end; offset += MAX_RANGE_LENGTH) {
    const length = Math.min(MAX_RANGE_LENGTH, end - offset);
    const chunk = await readChunk(offset, length);
    if (chunk.length !== length) {
      throw new Error(`Incomplete file range at ${offset}: expected ${length} bytes, received ${chunk.length}.`);
    }
    data.set(chunk, offset - begin);
  }
  return data;
}
