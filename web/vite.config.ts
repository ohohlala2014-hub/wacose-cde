/// <reference types="vitest/config" />
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  server: { proxy: { "/api": "http://localhost:8080" } },
  test: { environment: "jsdom" },
  // Trình xem IFC (web-ifc + three.js) là gói riêng, chỉ tải khi mở mô hình.
  build: { chunkSizeWarningLimit: 5000 },
});
