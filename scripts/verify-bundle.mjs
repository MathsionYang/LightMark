import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import path from "node:path";
import { gzipSync } from "node:zlib";

const root = process.cwd();
const outputRoot = path.join(root, ".svelte-kit/output/client");
const manifestPath = path.join(outputRoot, ".vite/manifest.json");
const manifest = JSON.parse(await readFile(manifestPath, "utf8"));
const routeKey = Object.keys(manifest).find((key) => key.endsWith("/client-optimized/nodes/2.js"));
assert.ok(routeKey, "SvelteKit app route is present in the build manifest; run npm run build first");

function staticImports(key, seen = new Set()) {
  if (seen.has(key)) return seen;
  seen.add(key);
  for (const imported of manifest[key]?.imports ?? []) staticImports(imported, seen);
  return seen;
}

const initial = staticImports(routeKey);
const initialSources = [...initial].map((key) => `${key} ${manifest[key]?.src ?? ""}`);
const heavyMatchers = [
  /node_modules\/pdfjs-dist\//,
  /node_modules\/docx-preview\//,
  /node_modules\/marked\//,
  /node_modules\/highlight\.js\/(?:es\/core|es\/languages)\//,
];
for (const matcher of heavyMatchers) {
  assert.equal(initialSources.some((source) => matcher.test(source)), false, `Initial route statically imports ${matcher}`);
}

const requiredLazyModules = [
  "node_modules/pdfjs-dist/build/pdf.mjs",
  "node_modules/docx-preview/dist/docx-preview.mjs",
  "node_modules/marked/lib/marked.esm.js",
  "node_modules/highlight.js/es/core.js",
];
for (const key of requiredLazyModules) {
  assert.equal(manifest[key]?.isDynamicEntry, true, `${key} remains a dynamic entry`);
}
for (const [key, entry] of Object.entries(manifest)) {
  if (key.startsWith("node_modules/highlight.js/es/languages/")) {
    assert.equal(entry.isDynamicEntry, true, `${key} is loaded on demand`);
  }
}

const config = JSON.parse(await readFile(path.join(root, "src-tauri/tauri.conf.json"), "utf8"));
const csp = config.app.security.csp;
for (const directive of [
  "default-src 'self' asset: http://asset.localhost",
  "img-src 'self' data: blob: asset:",
  "font-src 'self' data:",
  "style-src 'self' 'unsafe-inline'",
  "script-src 'self'",
  "connect-src ipc: http://ipc.localhost",
]) assert.ok(csp.includes(directive), `CSP includes ${directive}`);
assert.equal(/https:\/\/(?:cdn\.jsdelivr\.net|unpkg\.com|cdnjs\.cloudflare\.com)/i.test(csp), false);

const capability = JSON.parse(await readFile(path.join(root, "src-tauri/capabilities/default.json"), "utf8"));
assert.deepEqual(capability.permissions, [
  "dialog:allow-open",
  "dialog:allow-save",
  "core:event:allow-listen",
  "core:event:allow-unlisten",
  "core:window:allow-close",
  "core:window:allow-destroy",
  "core:window:allow-is-maximized",
  "core:window:allow-minimize",
  "core:window:allow-start-dragging",
  "core:window:allow-start-resize-dragging",
  "core:window:allow-toggle-maximize",
]);
const cargo = await readFile(path.join(root, "src-tauri/Cargo.toml"), "utf8");
for (const setting of ['codegen-units = 1', 'lto = true', 'opt-level = "s"', 'panic = "abort"', 'strip = true']) {
  assert.ok(cargo.includes(setting), `Release profile includes ${setting}`);
}

const assets = new Set([
  ...[...initial].map((key) => manifest[key]?.file),
  ...(manifest[routeKey]?.css ?? []),
].filter(Boolean));
const chunks = await Promise.all([...assets].map((file) => readFile(path.join(outputRoot, file))));
const initialBytes = chunks.reduce((all, bytes) => Buffer.concat([all, bytes]), Buffer.alloc(0));
const compressedBytes = gzipSync(initialBytes).length;
console.log(`Bundle checks passed. Initial route: ${assets.size} static assets, ${initialBytes.length} bytes (${compressedBytes} bytes gzip).`);
