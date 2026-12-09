import { beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ComponentProps } from "react";
import type { Design, Element } from "../../domain";
import { format } from "../../ui/messages";
import { boundsOf, dragTo } from "./geometry";
import { Stage } from "./Stage";

const text = (id: string, x: number, y: number, extra: Partial<Element> = {}) =>
  ({ id, kind: "text", x, y, w: 200, h: 100, rotation: 0, text: id, ...extra }) as Element;
const image = (id: string, aiNote?: string) =>
  ({ id, kind: "image", x: 500, y: 500, w: 100, h: 100, rotation: 0, src: "a", fit: "cover", ...(aiNote ? { aiNote } : {}) }) as Element;

const DESIGN: Design = {
  v: 1,
  canvas: { w: 1080, h: 1920, background: "#ffffff" },
  elements: [
    { ...text("bg", 0, 0), role: "background", w: 1080, h: 1920 } as Element,
    text("t1", 100, 200),
    text("out", 10, 200),
    { ...text("rot", 300, 800), rotation: 90 } as Element,
    image("noted", "매장 정면 사진, 간판이 보이게"),
    { ...image("plain"), x: 700 } as Element,
  ],
};
const MARGIN = { top: 50, bottom: 50, left: 50, right: 50 };

const onSelect = vi.fn();
const onMove = vi.fn();
const props = (over: Partial<ComponentProps<typeof Stage>> = {}): ComponentProps<typeof Stage> => ({
  design: DESIGN,
  layouts: {},
  urlOf: (k) => `asset://${k}`,
  label: "가을 정기세일",
  safeMargin: MARGIN,
  selectedId: null,
  scale: 0.5,
  onSelect,
  onMove,
  ...over,
});
const hit = (name: string) => screen.getByRole("button", { name });
const box = (el: HTMLElement) => [el.style.left, el.style.top, el.style.width, el.style.height];

beforeAll(() => {
  // jsdom 에 포인터 캡처가 없다.
  HTMLElement.prototype.setPointerCapture ??= () => undefined;
});
beforeEach(() => vi.clearAllMocks());

describe("선택", () => {
  it("요소를 누르면 onSelect(id), 선택되면 외접 상자 × 배율 자리에 테두리", () => {
    const { rerender } = render(<Stage {...props()} />);
    expect(screen.queryByTestId("selection")).not.toBeInTheDocument();
    fireEvent.pointerDown(hit("t1"), { button: 0 });
    expect(onSelect).toHaveBeenCalledExactlyOnceWith("t1");
    rerender(<Stage {...props({ selectedId: "t1" })} />);
    expect(box(screen.getByTestId("selection"))).toEqual(["50px", "100px", "100px", "50px"]);
    expect(hit("t1")).toHaveAttribute("aria-pressed", "true");
  });

  it("요소 밖을 누르면 선택 해제(null), 오른쪽 버튼은 무시", () => {
    render(<Stage {...props({ selectedId: "t1" })} />);
    fireEvent.pointerDown(hit("t1"), { button: 2 });
    expect(onSelect).not.toHaveBeenCalled();
    fireEvent.pointerDown(screen.getByTestId("stage"), { button: 0 });
    expect(onSelect).toHaveBeenCalledExactlyOnceWith(null);
  });

  it("키보드: Tab 으로 요소에 포커스, Enter 로 선택", async () => {
    const user = userEvent.setup();
    render(<Stage {...props()} />);
    await user.tab();
    expect(hit("t1")).toHaveFocus();
    await user.keyboard("{Enter}");
    expect(onSelect).toHaveBeenCalledExactlyOnceWith("t1");
  });

  it("background 는 캔버스 버튼 없음: 배경 자리 클릭 = 선택 해제, 끌기 없음", () => {
    render(<Stage {...props({ selectedId: "t1" })} />);
    expect(screen.queryByRole("button", { name: "bg" })).not.toBeInTheDocument();
    expect(screen.getByTestId("stage").querySelector('button[data-el="bg"]')).toBeNull();
    // 배경 그림(DesignView 의 SVG 요소) 자체를 눌러도 배경이 선택되지 않는다.
    const bg = screen.getByTestId("stage").querySelector('g[data-el="bg"]') as SVGElement;
    fireEvent.pointerDown(bg, { button: 0, clientX: 0, clientY: 0 });
    fireEvent.pointerMove(bg, { clientX: 50, clientY: 50 });
    expect(onSelect).toHaveBeenCalledExactlyOnceWith(null);
    expect(onMove).not.toHaveBeenCalled();
  });

  it("회전 요소는 외접 상자로 테두리(90° 200×100 → 100×200)", () => {
    render(<Stage {...props({ selectedId: "rot" })} />);
    // 중심 (400,850), 외접 100×200 → (350,750) × 0.5
    expect(box(screen.getByTestId("selection"))).toEqual(["175px", "375px", "50px", "100px"]);
  });
});

describe("드래그", () => {
  it("배율 0.5 에서 (dx,dy) → 시작 + d÷0.5, 정수 반올림", () => {
    render(<Stage {...props()} />);
    fireEvent.pointerDown(hit("t1"), { button: 0, clientX: 100, clientY: 100 });
    fireEvent.pointerMove(hit("t1"), { clientX: 115.75, clientY: 92.9 });
    // x 100 + 31.5 → 132, y 200 − 14.2 → 186
    expect(onMove).toHaveBeenLastCalledWith("t1", 132, 186);
  });

  it("범위 밖은 범위 끝으로, 놓은 뒤 움직임은 이동 아님", () => {
    render(<Stage {...props()} />);
    fireEvent.pointerDown(hit("t1"), { button: 0, clientX: 0, clientY: 0 });
    fireEvent.pointerMove(hit("t1"), { clientX: 1e6, clientY: -1e6 });
    expect(onMove).toHaveBeenLastCalledWith("t1", 32768, -16384);
    fireEvent.pointerUp(hit("t1"));
    fireEvent.pointerMove(hit("t1"), { clientX: 5, clientY: 5 });
    expect(onMove).toHaveBeenCalledTimes(1);
  });

  it("결과가 시작·직전 위치와 같으면 onMove 안 부름", () => {
    render(<Stage {...props()} />);
    fireEvent.pointerDown(hit("t1"), { button: 0, clientX: 100, clientY: 100 });
    // 0.2px ÷ 0.5 = 0.4 → 반올림 0 → 시작 위치 그대로
    fireEvent.pointerMove(hit("t1"), { clientX: 100.2, clientY: 100 });
    fireEvent.pointerMove(hit("t1"), { clientX: 100, clientY: 100 });
    expect(onMove).not.toHaveBeenCalled();
    fireEvent.pointerMove(hit("t1"), { clientX: 105, clientY: 100 });
    fireEvent.pointerMove(hit("t1"), { clientX: 105.1, clientY: 100 });
    expect(onMove).toHaveBeenCalledExactlyOnceWith("t1", 110, 200);
  });

  it("dragTo: NaN·Infinity·배율 0 은 null(무시)", () => {
    expect(dragTo({ x: 0, y: 0 }, NaN, 0, 1)).toBeNull();
    expect(dragTo({ x: 0, y: 0 }, 0, Infinity, 1)).toBeNull();
    expect(dragTo({ x: 0, y: 0 }, 1, 1, 0)).toBeNull();
    expect(dragTo({ x: 0, y: 0 }, 0, 0, 0)).toBeNull();
    expect(dragTo({ x: 10, y: 20 }, -2.5, 2.4, 0.5)).toEqual({ x: 5, y: 25 });
  });

  it("boundsOf: 45° 정사각형은 √2 배", () => {
    const b = boundsOf({ x: 0, y: 0, w: 100, h: 100, rotation: 45 });
    expect(b.w).toBeCloseTo(100 * Math.SQRT2);
    expect(b.x).toBeCloseTo(50 - 50 * Math.SQRT2);
  });
});

describe("안전 여백 침범", () => {
  it("침범 요소만 점선 + 글자 표시, background 는 제외, 편집(선택) 허용", () => {
    render(<Stage {...props()} />);
    const marks = screen.getAllByTestId("safe-out");
    expect(marks).toHaveLength(1);
    expect(box(marks[0])).toEqual(["5px", "100px", "100px", "50px"]);
    expect(marks[0]).toHaveTextContent(format("L_SAFE_OUT"));
    fireEvent.pointerDown(hit("out"), { button: 0 });
    expect(onSelect).toHaveBeenCalledExactlyOnceWith("out");
  });
});

describe("설명 툴팁", () => {
  it("설명 있는 이미지에 마우스를 올리면 설명 그대로, 벗어나면 사라짐", () => {
    render(<Stage {...props()} />);
    const [noted] = screen.getAllByRole("button", { name: format("L_KIND_IMAGE") });
    fireEvent.pointerMove(noted);
    expect(screen.getByRole("tooltip")).toHaveTextContent("매장 정면 사진, 간판이 보이게");
    fireEvent.pointerLeave(screen.getByTestId("stage"));
    expect(screen.queryByRole("tooltip")).not.toBeInTheDocument();
  });

  it("키보드 포커스 때도 보이고 aria-describedby 로 연결, 포커스 잃으면 사라짐", () => {
    render(<Stage {...props()} />);
    const [noted, plain] = screen.getAllByRole("button", { name: format("L_KIND_IMAGE") });
    expect(noted).not.toHaveAttribute("aria-describedby");
    fireEvent.focus(noted);
    const tip = screen.getByRole("tooltip");
    expect(tip).toHaveTextContent("매장 정면 사진, 간판이 보이게");
    expect(noted).toHaveAttribute("aria-describedby", tip.id);
    expect(noted).toHaveAccessibleDescription("매장 정면 사진, 간판이 보이게");
    fireEvent.blur(noted);
    fireEvent.focus(plain);
    expect(screen.queryByRole("tooltip")).not.toBeInTheDocument();
    expect(plain).not.toHaveAttribute("aria-describedby");
  });

  it("설명 없는 이미지·텍스트는 툴팁 없음", () => {
    render(<Stage {...props()} />);
    const [, plain] = screen.getAllByRole("button", { name: format("L_KIND_IMAGE") });
    fireEvent.pointerMove(plain);
    expect(screen.queryByRole("tooltip")).not.toBeInTheDocument();
    fireEvent.pointerMove(hit("t1"));
    expect(screen.queryByRole("tooltip")).not.toBeInTheDocument();
  });
});
