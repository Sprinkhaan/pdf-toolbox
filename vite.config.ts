import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import { viteStaticCopy } from "vite-plugin-static-copy";

export default defineConfig({
  plugins: [
    react(),
    viteStaticCopy({
      targets: ["cmaps", "standard_fonts", "iccs", "wasm"].map((folder) => ({
        src: `node_modules/pdfjs-dist/${folder}`,
        dest: "pdf-assets",
      })),
    }),
  ],
  clearScreen: false,
  server: { watch: { ignored: ["**/src-tauri/**"] } },
});
