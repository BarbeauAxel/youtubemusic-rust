import { defineConfig } from "vite";
import { resolve } from "node:path";

// Local windows (title bar, settings, mini player): multi-page, no framework.
export default defineConfig({
  root: "src",
  base: "./",
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  build: {
    outDir: "../dist",
    emptyOutDir: true,
    target: "es2022",
    rollupOptions: {
      input: {
        titlebar: resolve(__dirname, "src/titlebar.html"),
        settings: resolve(__dirname, "src/settings.html"),
        miniplayer: resolve(__dirname, "src/miniplayer.html"),
        authorize: resolve(__dirname, "src/authorize.html"),
      },
    },
  },
});
