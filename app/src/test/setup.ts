import "@testing-library/jest-dom/vitest";
import { cleanup } from "@testing-library/react";
import { afterEach } from "vitest";

// globals 를 켜지 않아 Testing Library 자동 정리가 돌지 않으므로 직접 등록한다.
afterEach(cleanup);

// jsdom 에 없는 matchMedia(AppFrame 의 테마 훅이 부름). OS 밝기를 바꾸는 테스트는 직접 모의를 덮어쓴다.
window.matchMedia = (media: string) =>
  ({ media, matches: false, addEventListener: () => undefined, removeEventListener: () => undefined }) as unknown as MediaQueryList;
