export type MarkType = "highlight" | "note";
export type MarkFormat = "text" | "code" | "markdown" | "pdf" | "docx";

export type TextAnchor = {
  start: number;
  end: number;
  prefix: string;
  suffix: string;
  textQuote: string;
  textHash: string;
};

export type PdfRect = { x: number; y: number; width: number; height: number };

export type PdfAnchor = {
  page: number;
  rects: PdfRect[];
  textQuote: string;
  prefix: string;
  suffix: string;
  selectionType?: "region";
};

export type DocxAnchor = {
  textQuote: string;
  prefix: string;
  suffix: string;
};

export type MarkAnchor = TextAnchor | PdfAnchor | DocxAnchor;

export type Mark = {
  id: string;
  type: MarkType;
  format: MarkFormat;
  color: string;
  note: string;
  createdAt: number;
  updatedAt: number;
  anchor: MarkAnchor;
  orphan?: boolean;
};

export type Sidecar = {
  version: 1;
  file: string;
  fileSize: number;
  mtime: number;
  marks: Mark[];
};
