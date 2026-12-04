import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import type { LogoAnchor } from "../../domain";
import { Preview } from "./Preview";

const ZERO = { top: 0, bottom: 0, left: 0, right: 0 };
const SAFE = { top: 100, bottom: 50, left: 40, right: 20 };
type P = Parameters<typeof Preview>[0];
const BASE: P = { w: 1080, h: 1920, cols: 1, rows: 1, safe: ZERO, anchor: "none" };
const draw = (p: Partial<P>) => render(<Preview {...BASE} {...p} />);
const attrs = (el: Element, ...names: string[]) => names.map((n) => Number(el.getAttribute(n)));
const xs = (id: string, a: string) => screen.queryAllByTestId(id).map((el) => Number(el.getAttribute(a)));

describe("Preview viewBox", () => {
  it("세로 프리셋은 실제 px 로 viewBox 를 둔다", () => {
    draw({});
    expect(screen.getByTestId("preview").getAttribute("viewBox")).toBe("0 0 1080 1920");
  });

  it("가로 프리셋도 실제 px 로 둔다", () => {
    draw({ w: 3840, h: 2160 });
    expect(screen.getByTestId("preview").getAttribute("viewBox")).toBe("0 0 3840 2160");
  });
});

describe("Preview 분할선", () => {
  it("1×1 이면 선이 없다", () => {
    draw({});
    expect(screen.queryAllByTestId("vline")).toHaveLength(0);
    expect(screen.queryAllByTestId("hline")).toHaveLength(0);
  });

  it("나눠떨어지면 cols-1·rows-1 개를 고르게 긋는다", () => {
    draw({ w: 1920, h: 1080, cols: 3, rows: 2 });
    expect(xs("vline", "x1")).toEqual([640, 1280]);
    expect(xs("hline", "y1")).toEqual([540]);
  });

  it("나머지 px 는 마지막 열·행에 더한다(선 = floor(변/개수)*i)", () => {
    draw({ w: 1000, h: 1080, cols: 3, rows: 7 });
    expect(xs("vline", "x1")).toEqual([333, 666]);
    expect(xs("hline", "y1")).toEqual([154, 308, 462, 616, 770, 924]);
  });

  it("선은 변 끝에서 끝까지 긋는다", () => {
    draw({ w: 1920, h: 1080, cols: 2, rows: 2 });
    expect(attrs(screen.getByTestId("vline"), "y1", "y2")).toEqual([0, 1080]);
    expect(attrs(screen.getByTestId("hline"), "x1", "x2")).toEqual([0, 1920]);
  });
});

describe("Preview 안전 여백·로고", () => {
  it("안전 여백 사각형은 여백만큼 안쪽", () => {
    draw({ safe: SAFE });
    expect(attrs(screen.getByTestId("safeBox"), "x", "y", "width", "height")).toEqual([40, 100, 1020, 1770]);
  });

  it("anchor none 이면 로고 표시가 없다", () => {
    draw({ safe: SAFE, logoUrl: "popasset://logos/a.png" });
    expect(screen.queryByTestId("logoMark")).toBeNull();
  });

  // 로고 270×95(짧은 변 1080/4, 높이 0.35배), 안전 영역 x 40~1060, y 100~1870.
  it.each<[LogoAnchor, number, number]>([
    ["tl", 40, 100],
    ["tr", 790, 100],
    ["bl", 40, 1775],
    ["br", 790, 1775],
    ["bc", 415, 1775],
  ])("anchor %s 는 안전 영역 안쪽 (%d, %d)", (anchor, x, y) => {
    draw({ safe: SAFE, anchor });
    expect(attrs(screen.getByTestId("logoMark"), "x", "y", "width", "height")).toEqual([x, y, 270, 95]);
  });

  it("logoUrl 이 있어도 외부 이미지를 싣지 않는다", () => {
    const { container } = draw({ anchor: "tl", logoUrl: "popasset://logos/a.png" });
    expect(container.querySelector("image")).toBeNull();
    expect(screen.getByTestId("logoMark")).toBeTruthy();
  });
});

describe("Preview 잘못된 값", () => {
  it.each<[string, Partial<P>]>([
    ["너비 NaN", { w: NaN }],
    ["너비 15", { w: 15 }],
    ["높이 16385", { h: 16385 }],
    ["소수 너비", { w: 1080.5 }],
    ["분할 0", { cols: 0 }],
    ["분할 9", { rows: 9 }],
    ["여백 위가 높이 절반 초과", { safe: { ...ZERO, top: 961 } }],
    ["여백 왼쪽 음수", { safe: { ...ZERO, left: -1 } }],
  ])("%s 이면 선·사각형 없이 빈 상자", (_name, p) => {
    const { container } = draw({ cols: 2, rows: 2, anchor: "tl", ...p });
    expect(container.querySelector("svg")).toBeNull();
    expect(container.querySelectorAll("line, rect")).toHaveLength(0);
    expect(screen.getByTestId("preview")).toBeTruthy();
  });

  it("여백이 정확히 절반이면 그린다", () => {
    draw({ safe: { ...ZERO, top: 960, left: 540 } });
    expect(screen.getByTestId("safeBox")).toBeTruthy();
  });
});

describe("Preview 접근성", () => {
  it("role=img 와 카탈로그 라벨", () => {
    draw({ cols: 2, rows: 1 });
    expect(screen.getByRole("img").getAttribute("aria-label")).toBe("1080×1920 미리보기, 분할 2×1");
  });
});
