// 가이드 캡처 진입점: 시계를 고정한 뒤 앱 화면(src/main.tsx)을 불러온다. 날짜·"방금"·초기화 남은 시간이 찍을 때마다 같게.
// 인자 없는 `new Date()`·`Date.now()` 만 바꾼다 — 기준 시각 + 페이지를 연 뒤 흐른 시간.
const NOW = Date.parse("2026-12-16T10:30:00+09:00");
const opened = performance.now();
const now = () => NOW + Math.floor(performance.now() - opened);

class FakeDate extends Date {
  constructor(...args: unknown[]) {
    super(...((args.length ? args : [now()]) as [number]));
  }

  static now = now;
}
globalThis.Date = FakeDate as DateConstructor;

void import("../../src/main");
