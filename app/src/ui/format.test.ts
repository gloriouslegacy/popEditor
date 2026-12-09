import { describe, expect, it } from "vitest";
import { formatDateTime } from "./format";

describe("formatDateTime", () => {
  it("날짜·분까지 남기고 T 를 공백으로", () => {
    expect(formatDateTime("2026-12-09T14:05:33+09:00")).toBe("2026-12-09 14:05");
  });

  it("오프셋을 시간대 변환 없이 그대로 무시한다", () => {
    expect(formatDateTime("2026-01-01T00:00:00.123Z")).toBe("2026-01-01 00:00");
    expect(formatDateTime("2025-12-31T23:59:59-05:00")).toBe("2025-12-31 23:59");
  });
});
