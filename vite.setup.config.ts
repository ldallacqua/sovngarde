import { fileURLToPath, URL } from "node:url";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

// The setup window's UI (setup.html), built to dist-setup/ for crates/setup to embed.
// In development, `pnpm dev` serves it at /setup.html with a simulated Rust side (src/setup/bridge.ts).
export default defineConfig({
  plugins: [react(), tailwindcss()],
  resolve: {
    alias: { "@": fileURLToPath(new URL("./src", import.meta.url)) },
  },
  build: {
    outDir: "dist-setup",
    emptyOutDir: true,
    target: "es2022",
    sourcemap: false,
    chunkSizeWarningLimit: 1200,
    rollupOptions: { input: fileURLToPath(new URL("./setup.html", import.meta.url)) },
  },
});
