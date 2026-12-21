import { defineConfig } from "vitest/config";
import { FORMAT_ONLY_ALIAS } from "./build/config.ts";

// Tests cover plain logic, so the build plugins are not loaded. The alias is,
// so catalog tests format messages the way the built app does.
export default defineConfig({
  resolve: { alias: [FORMAT_ONLY_ALIAS] },
  test: {
    include: ["src/**/*.test.ts", "build/**/*.test.ts"],
    environment: "node",
    // Bundle use-intl like the build does, so the alias reaches its imports.
    server: { deps: { inline: ["use-intl"] } },
  },
});
