import { defineConfig } from "vite";

export default defineConfig({
  server: {
    watch: {
      // Rust's generated files can be locked while Cargo is building.
      ignored: ["**/src-tauri/**"],
    },
  },
});
