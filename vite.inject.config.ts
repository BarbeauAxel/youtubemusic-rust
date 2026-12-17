import { defineConfig } from "vite";
import { resolve } from "node:path";

// The script injected into music.youtube.com: a single self-contained IIFE
// written to src-tauri/inject/ytmr.js (committed so `cargo` builds alone).
export default defineConfig({
  publicDir: false,
  build: {
    outDir: "src-tauri/inject",
    emptyOutDir: false,
    minify: "esbuild",
    target: "es2020",
    lib: {
      entry: resolve(__dirname, "src/inject/index.ts"),
      formats: ["iife"],
      name: "ytmr",
      fileName: () => "ytmr.js",
    },
  },
});
