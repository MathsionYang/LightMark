import { cpSync, mkdirSync } from "node:fs";
import { join } from "node:path";

const root = process.cwd();
for (const asset of ["cmaps", "standard_fonts"]) {
  cpSync(join(root, "node_modules", "pdfjs-dist", asset), join(root, "static", "pdfjs", asset), {
    recursive: true,
    force: true,
  });
}
mkdirSync(join(root, "static", "pdfjs"), { recursive: true });
