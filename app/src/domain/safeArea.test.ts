import { describe, expect, it } from "vitest";
import basic from "../../shared/fixtures/design/v1/basic.json";
import table from "../../shared/fixtures/safe-area/cases.json";
import { isInSafeArea, safeAreaViolations, type Design, type Element } from ".";

type Box = Pick<Element, "role" | "x" | "y" | "w" | "h" | "rotation">;

describe("안전 여백 판정 — Rust warnings.rs 와 공유 fixture", () => {
  it.each(table.cases)("$name", (c) => {
    expect(isInSafeArea(c as Box, table.canvas, table.safeMargin)).toBe(!c.violates);
  });

  it("시안 단위: basic.json 을 여백 0 으로 보면 x=-20·12.5° 가격 요소만 침범(Rust t5_6 과 같음)", () => {
    const safeMargin = { top: 0, bottom: 0, left: 0, right: 0 };
    expect(safeAreaViolations(basic as Design, { safeMargin })).toEqual(["c0ffee01"]);
  });
});
