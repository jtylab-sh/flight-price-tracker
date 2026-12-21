import optimizeLocales from "@react-aria/optimize-locales-plugin";
import babel from "@rolldown/plugin-babel";
import react, { reactCompilerPreset } from "@vitejs/plugin-react";
import { defineConfig } from "vite";
import { colorTokens } from "./build/colorTokens.ts";
import { compressAssets } from "./build/compressAssets.ts";
import { FORMAT_ONLY_ALIAS, SEED_COLOR } from "./build/config.ts";
import { icuMessages } from "./build/icuMessages.ts";
import { svgPath } from "./build/svgPath.ts";

export default defineConfig(({ mode }) => ({
  plugins: [
    react(),
    babel({ presets: [reactCompilerPreset()] }),
    // React Aria ships strings for 30+ locales; keep the app's two.
    optimizeLocales.vite({ locales: ["en-US", "it-IT"] }),
    colorTokens(SEED_COLOR),
    svgPath(),
    icuMessages(),
    compressAssets(),
  ],
  resolve: { alias: [FORMAT_ONLY_ALIAS] },
  server: {
    proxy: { "/api": "http://localhost:8080" },
    // The airport list lives in the repo's data/, shared with the server.
    fs: { allow: [".", "../data"] },
  },
  build: {
    // `vite build --mode measure` (CI) writes the chunk graph for size-limit;
    // the shipped build does not need it.
    manifest: mode === "measure",
  },
}));
