import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// `/` 로 시작하는 바꿀 경로는 root(app/) 기준이다. 노드 경로 모듈을 쓰지 않아 tsconfig types(vite/client)만으로 타입 검사된다.
const FAKE = "/scripts/guide/fake/tauri.ts";

// 가이드 캡처 전용(app/ 에서 실행): 앱 화면 코드(src/)를 그대로 띄우고 Tauri 모듈 두 개만 가짜로 바꾼다. 포트는 개발 서버 1420 과 겹치지 않게.
export default defineConfig({
  cacheDir: "node_modules/.vite-guide",
  plugins: [react()],
  clearScreen: false,
  logLevel: "warn",
  resolve: {
    alias: [
      { find: /^@tauri-apps\/api\/core$/, replacement: FAKE },
      { find: /^@tauri-apps\/plugin-log$/, replacement: FAKE },
    ],
  },
  server: { port: 1430, strictPort: true, host: "127.0.0.1", hmr: false, watch: null },
});
