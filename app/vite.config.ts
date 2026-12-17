import { defineConfig } from "vite";
import { configDefaults } from "vitest/config";
import react from "@vitejs/plugin-react";

// Tauri 권장 설정: 고정 포트, Rust 오류를 가리지 않음, src-tauri 감시 제외.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**"] },
  },
  envPrefix: ["VITE_", "TAURI_ENV_"],
  build: {
    // Windows WebView2(Chromium) 기준.
    target: "chrome105",
  },
  test: {
    environment: "jsdom",
    setupFiles: ["src/test/setup.ts"],
    // scripts/ 아래 시험은 node 내장 시험(node --test)이라 vitest 가 모으지 않는다.
    exclude: [...configDefaults.exclude, "scripts/**/*.test.mjs"],
    // vitest 는 CSS 를 빈 글로 바꾼다. 토큰 시험(ui/tokens.test.ts)이 원문을 읽도록 이 import 만 살린다.
    css: { include: [/\/ui\/tokens\.css\?raw$/] },
  },
});
