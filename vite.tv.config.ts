// The TV app (LG webOS first): the same Svelte code as the other apps, with
// its own page for the remote control (src/tv/), built into dist-tv/ with
// relative paths so it runs from the app package (tools/build-tv.sh).
import { defineConfig, type Plugin } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import legacy from "@vitejs/plugin-legacy";
import { fileURLToPath } from "node:url";

// Svelte scopes nested selectors with `:where(.svelte-xyz)`, which Chromium
// 68 doesn't know: it drops the whole rule (`.card img`, `.row > * + *`...).
// Plain classes instead, a little more specific, which these styles allow.
const plainScopes: Plugin = {
  name: "tv-plain-svelte-scopes",
  enforce: "pre",
  transform(code, id) {
    if (!/\.svelte\?svelte&type=style/.test(id)) return null;
    return { code: code.replace(/:where\((\.svelte-[a-z0-9]+)\)/g, "$1"), map: null };
  },
};

export default defineConfig({
  root: fileURLToPath(new URL("./tv", import.meta.url)),
  base: "./",
  plugins: [
    svelte({ configFile: fileURLToPath(new URL("./svelte.config.js", import.meta.url)) }),
    plainScopes,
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
