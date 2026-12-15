import { describe, expect, it } from "vitest";
import { formatCount, formatDateTime, formatTime, pixelsText } from "./format";
import { setLanguage } from "./messages";

/** 정확한 글자 대신 구성 낱말을 차례대로 담는지 본다(Intl 데이터 판본 차이를 견디도록). */
const inOrder = (parts: string[]) => new RegExp(parts.map((p) => `(?<!\\d)${p}(?!\\d)`).join("[^]*"));

describe("pixelsText", () => {
  it.each([
    [40_000_000, "4천만"],
    [10_000_000, "1천만"],
    [25_000_000, "2천5백만"],
    [40_500_000, "4천50만"],
    [1_000_000, "1백만"],
    [500_000, "50만"],
    [10_000, "1만"],
    [12_345_678, "12345678"],
    [40_000_001, "40000001"],
    [100_000_000, "100000000"],
    [0, "0"],
  ])("ko %d → %s (백엔드 pixels_text 와 같은 표)", (n, want) => {
    expect(pixelsText(n)).toBe(want);
  });

  it.each([
    [40_000_000, "40,000,000"],
    [12_345_678, "12,345,678"],
    [500_000, "500,000"],
    [0, "0"],
  ])("en %d → %s (만 단위 없이 쉼표)", (n, want) => {
    setLanguage("en");
    expect(pixelsText(n)).toBe(want);
  });
});

describe("formatCount", () => {
  it.each(["ko", "en"] as const)("%s 는 천 단위 쉼표", (lang) => {
    setLanguage(lang);
    expect(formatCount(1_234_567)).toBe("1,234,567");
    expect(formatCount(999)).toBe("999");
  });
});

describe("formatDateTime", () => {
  it("ko 는 연·월·일·오후 시:분", () => {
    const text = formatDateTime("2026-12-15T15:04:33+09:00");
    expect(text).toMatch(inOrder(["2026", "12", "15", "오후", "3:04"]));
    expect(text).not.toMatch(/PM|15:04/);
  });

  it("en 은 월 이름·일·연·시:분 PM", () => {
    setLanguage("en");
    const text = formatDateTime("2026-12-15T15:04:33+09:00");
    expect(text).toMatch(inOrder(["Dec", "15", "2026", "3:04", "PM"]));
    expect(text).not.toMatch(/오후/);
  });

  it("오프셋을 시간대 변환 없이 저장 시각 그대로 쓴다", () => {
    expect(formatDateTime("2026-01-01T00:00:00.123Z")).toMatch(inOrder(["2026", "1", "1", "오전", "12:00"]));
    expect(formatDateTime("2025-12-31T23:59:59-05:00")).toMatch(inOrder(["2025", "12", "31", "오후", "11:59"]));
    setLanguage("en");
    expect(formatDateTime("2025-12-31T23:59:59-05:00")).toMatch(inOrder(["Dec", "31", "2025", "11:59", "PM"]));
    expect(formatDateTime("2026-01-01T09:05:00+14:00")).toMatch(inOrder(["Jan", "1", "2026", "9:05", "AM"]));
  });

  it("형식이 깨진 값은 예외 없이 원문 앞 16자(T → 공백)", () => {
    expect(formatDateTime("garbage")).toBe("garbage");
    expect(formatDateTime("2026-1x-04T09:42:00+09:00")).toBe("2026-1x-04 09:42");
    expect(formatDateTime("")).toBe("");
  });
});

describe("formatTime", () => {
  const at = new Date(2026, 11, 15, 15, 4);

  it("ko 는 오후 시:분", () => {
    expect(formatTime(at)).toMatch(inOrder(["오후", "3:04"]));
  });

  it("en 은 시:분 PM", () => {
    setLanguage("en");
    expect(formatTime(at)).toMatch(inOrder(["3:04", "PM"]));
    expect(formatTime(new Date(2026, 0, 1, 9, 5))).toMatch(inOrder(["9:05", "AM"]));
  });
});
