import babel from "@rolldown/plugin-babel";
import react, { reactCompilerPreset } from "@vitejs/plugin-react";
import { defineConfig } from "vite";
import { colorTokens } from "./build/colorTokens.ts";
import { compressAssets } from "./build/compressAssets.ts";
import {
  FORMAT_ONLY_ALIAS,
  REACT_ARIA_LOCALES,
  SEED_COLOR,
} from "./build/config.ts";
import { icuMessages } from "./build/icuMessages.ts";
import { svgPath } from "./build/svgPath.ts";
import { trimReactAria } from "./build/trimReactAria.ts";

export default defineConfig(({ mode }) => ({
  plugins: [
    react(),
    babel({ presets: [reactCompilerPreset()] }),
    trimReactAria(REACT_ARIA_LOCALES),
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
    rolldownOptions: {
      output: {
        codeSplitting: {
          groups: [
            // Libraries change with their versions, not with each release.
            {
              name: "vendor",
              tags: ["$initial"],
              test: /[\\/]node_modules[\\/]/,
              priority: 1,
            },
            { name: "maplibre", test: /[\\/]maplibre-gl[\\/]/ },
            // Our own code that the app needs to start, in one file. Without
            // this, each part that a lazy page uses too gets a file of its
            // own, and many small files compress worse than one. The entry
            // stays out: Vite would drop its file, and size-limit starts
            // from it.
            {
              name: "app",
              tags: ["$initial"],
              test: (id) => !/[\\/](index\.html|main\.tsx)$/.test(id),
            },
          ],
        },
      },
    },
  },
}));
