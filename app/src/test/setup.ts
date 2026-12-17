import "@testing-library/jest-dom/vitest";
import { cleanup } from "@testing-library/react";
import { afterEach, beforeEach, vi } from "vitest";

// globals 를 켜지 않아 Testing Library 자동 정리가 돌지 않으므로 직접 등록한다.
afterEach(cleanup);

// 시험의 화면 언어는 러너·PC 로캘과 무관하게 ko 로 시작한다(F14 가정).
// 정적 import 면 시험 파일의 vi.mock(카탈로그 사본)보다 먼저 messages 가 적재돼 동적으로 부른다.
beforeEach(async () => (await import("../ui/messages")).setLanguage("ko"));
// 설정 언어 system 은 OS 언어를 따르므로(shell useGeneralAttrs) OS 언어도 ko 로 둔다. jsdom 값은 en-US.
beforeEach(() => vi.spyOn(navigator, "language", "get").mockReturnValue("ko-KR"));

// jsdom 에 없는 scrollIntoView(설정 창이 묶음 제목으로 스크롤, F26). 호출을 보는 시험은 spyOn 으로 덮는다.
Element.prototype.scrollIntoView = () => undefined;

// jsdom 에 없는 matchMedia(AppFrame 의 테마 훅이 부름). OS 밝기를 바꾸는 테스트는 직접 모의를 덮어쓴다.
window.matchMedia = (media: string) =>
  ({ media, matches: false, addEventListener: () => undefined, removeEventListener: () => undefined }) as unknown as MediaQueryList;
