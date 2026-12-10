import react from "@vitejs/plugin-react";
import path from "path";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [react()],
  base: "./",
  build: {
    outDir: "dist",
    rollupOptions: {
      input: {
        main: path.resolve(__dirname, "index.html"),
        tray: path.resolve(__dirname, "tray.html"),
        notification: path.resolve(__dirname, "notification.html"),
      },
    },
  },
  server: {
    port: 5173,
    strictPort: true,
  },
});
