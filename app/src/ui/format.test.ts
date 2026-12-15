import { describe, expect, it } from "vitest";
import { formatDateTime, pixelsText } from "./format";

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
  ])("%d → %s (백엔드 pixels_text 와 같은 표)", (n, want) => {
    expect(pixelsText(n)).toBe(want);
  });
});

describe("formatDateTime", () => {
  it("날짜·분까지 남기고 T 를 공백으로", () => {
    expect(formatDateTime("2026-12-09T14:05:33+09:00")).toBe("2026-12-09 14:05");
  });

  it("오프셋을 시간대 변환 없이 그대로 무시한다", () => {
    expect(formatDateTime("2026-01-01T00:00:00.123Z")).toBe("2026-01-01 00:00");
    expect(formatDateTime("2025-12-31T23:59:59-05:00")).toBe("2025-12-31 23:59");
  });
});
