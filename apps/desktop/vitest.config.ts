import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  test: {
    environment: "jsdom",
    globals: true,
    // UI flow tests take 2-3s on a fast machine; CI runners are slower.
    testTimeout: 20_000,
  },
});
