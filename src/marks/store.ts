import { invoke } from "@tauri-apps/api/core";
import type { Mark, MarkFormat, Sidecar } from "./types";

export async function readSidecar(filePath: string): Promise<Sidecar | null> {
  return invoke<Sidecar | null>("read_sidecar", { sourcePath: filePath });
}

export async function writeSidecar(filePath: string, sidecar: Sidecar): Promise<Sidecar> {
  return invoke<Sidecar>("write_sidecar", { sourcePath: filePath, sidecar });
}

export function createMark(format: MarkFormat, type: Mark["type"], anchor: Mark["anchor"], note = "", color = "#ffe58f"): Mark {
  const now = Date.now();
  return {
    id: crypto.randomUUID(),
    type,
    format,
    color,
    note,
    createdAt: now,
    updatedAt: now,
    anchor,
  };
}

export function emptySidecar(filePath: string): Sidecar {
  return { version: 1, file: filePath.split(/[\\/]/).pop() ?? filePath, fileSize: 0, mtime: 0, marks: [] };
}

export function visibleNotes(marks: Mark[]): Mark[] {
  return marks.filter((mark) => mark.type === "note");
}

export function updateNoteMark(mark: Mark, note: string, updatedAt = Date.now()): Mark {
  if (mark.type !== "note") throw new TypeError("Only note marks can be edited.");
  const trimmed = note.trim();
  if (!trimmed) throw new RangeError("Note text cannot be empty.");
  return { ...mark, note: trimmed, updatedAt };
}
