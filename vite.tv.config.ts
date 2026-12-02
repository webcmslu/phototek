// The TV app (LG webOS first): the same Svelte code as the other apps, with
// its own page for the remote control (src/tv/), built into dist-tv/ with
// relative paths so it runs from the app package (tools/build-tv.sh).
import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import legacy from "@vitejs/plugin-legacy";
import { fileURLToPath } from "node:url";

export default defineConfig({
  root: fileURLToPath(new URL("./tv", import.meta.url)),
  base: "./",
  plugins: [
    svelte({ configFile: fileURLToPath(new URL("./svelte.config.js", import.meta.url)) }),
    // webOS 5 (2020 TVs) runs Chromium 68, and loads the app from file://,
    // where Chromium 68 refuses module scripts (empty MIME type): only the
    // legacy build, plain scripts with the polyfills Chromium 68 lacks.
    legacy({ targets: ["chrome >= 68"], renderModernChunks: false }),
  ],
  build: {
    outDir: fileURLToPath(new URL("./dist-tv", import.meta.url)),
    emptyOutDir: true,
  },
  server: { port: 1430 },
});
