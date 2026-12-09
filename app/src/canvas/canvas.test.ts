import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { renderHook, waitFor } from "@testing-library/react";
import type { Design, Element, FontRef, TextLayout } from "../domain";
import { ensureFonts } from "./fontFaces";
import { LayoutMemo, MEMO_MAX } from "./layoutMemo";
import { useLayouts, type LayoutFetch, type LayoutInput } from ".";

const font: FontRef = { family: "Pretendard", weight: 400 };

function textEl(id: string, text: string, over: Partial<Element> = {}): Element {
  return { id, kind: "text", x: 0, y: 0, w: 300, h: 40, rotation: 0, text, font, size: 24, color: "#000000", align: "left", lineHeight: 1.2, ...over } as Element;
}

const designOf = (elements: Element[]): Design => ({ canvas: { w: 1080, h: 1080, background: "#ffffff" }, elements }) as Design;

function layoutOf(input: LayoutInput, family = input.family): TextLayout {
  const range = { start: 0, end: new TextEncoder().encode(input.content).length };
  const run = { font: { family, weight: input.weight }, textRange: range, width: 10, glyphs: [] };
  return { lines: [{ textRange: range, x: 0, baselineY: 20, width: 10, runs: [run] }], contentHeight: 29, fallback: false };
}

/** 입력마다 레이아웃을 돌려주고 받은 입력을 기록하는 레이아웃 함수 대역(ipc 경계). */
const fakeFetch = () => vi.fn<LayoutFetch>(async (texts) => texts.map((t) => layoutOf(t)));

const many = (n: number, prefix: string) => Array.from({ length: n }, (_, i) => textEl(`e${i}`, `${prefix}${i}`));

describe("LayoutMemo", () => {
  it("같은 키는 다시 부르지 않고, 이동·회전·색만 바뀌어도 다시 부르지 않는다", async () => {
    const memo = new LayoutMemo();
    const fetch = fakeFetch();
    const first = await memo.layoutsFor(designOf([textEl("a", "안녕")]), fetch, 1);
    const moved = designOf([textEl("a", "안녕", { x: 50, y: 70, rotation: 30, color: "#ff0000" } as Partial<Element>)]);
    const again = await memo.layoutsFor(moved, fetch, 1);
    expect(fetch).toHaveBeenCalledTimes(1);
    expect(again.a).toBe(first.a);
  });

  it("없는 키만 한 호출로 묶고, 같은 키의 요소는 한 번만 보낸다(width = el.w)", async () => {
    const memo = new LayoutMemo();
    const fetch = fakeFetch();
    await memo.layoutsFor(designOf([textEl("a", "하나")]), fetch, 1);
    const design = designOf([textEl("a", "하나"), textEl("b", "둘", { w: 512 }), textEl("c", "둘", { w: 512 })]);
    const got = await memo.layoutsFor(design, fetch, 1);
    expect(fetch).toHaveBeenCalledTimes(2);
    expect(fetch.mock.calls[1][0]).toEqual([
      { content: "둘", family: "Pretendard", weight: 400, size: 24, lineHeight: 1.2, width: 512, align: "left" },
    ]);
    expect(Object.keys(got)).toEqual(["a", "b", "c"]);
    expect(got.b).toBe(got.c);
  });

  it("폭·크기·정렬·행간·굵기 중 하나가 바뀌면 그 요소만 다시 부른다", async () => {
    const memo = new LayoutMemo();
    const fetch = fakeFetch();
    await memo.layoutsFor(designOf([textEl("a", "가")]), fetch, 1);
    const changes: Partial<Element>[] = [{ w: 301 }, { size: 25 }, { align: "center" }, { lineHeight: 1.5 }, { font: { family: "Pretendard", weight: 700 } }];
    for (const over of changes) await memo.layoutsFor(designOf([textEl("a", "가", over)]), fetch, 1);
    expect(fetch).toHaveBeenCalledTimes(1 + changes.length);
  });

  it(`LRU ${MEMO_MAX}: 넘치면 가장 오래 안 쓴 키를 버린다(호출당 elementsMax 개)`, async () => {
    const memo = new LayoutMemo();
    const fetch = fakeFetch();
    await memo.layoutsFor(designOf(many(MEMO_MAX, "t")), fetch, 1);
    await memo.layoutsFor(designOf([textEl("x", "t0")]), fetch, 1); // t0 을 최근으로
    await memo.layoutsFor(designOf([textEl("x", "new")]), fetch, 1); // t1 이 밀려남
    expect(fetch).toHaveBeenCalledTimes(2);
    await memo.layoutsFor(designOf([textEl("x", "t0")]), fetch, 1);
    expect(fetch).toHaveBeenCalledTimes(2);
    await memo.layoutsFor(designOf([textEl("x", "t1")]), fetch, 1);
    expect(fetch).toHaveBeenCalledTimes(3);

    const big = fakeFetch();
    await new LayoutMemo().layoutsFor(designOf(many(MEMO_MAX + 1, "u")), big, 1);
    expect(big.mock.calls.map(([texts]) => texts.length)).toEqual([MEMO_MAX, 1]);
  });

  it("폰트 목록 버전이 바뀌면 메모를 모두 비운다", async () => {
    const memo = new LayoutMemo();
    const fetch = fakeFetch();
    const design = designOf([textEl("a", "가"), textEl("b", "나")]);
    await memo.layoutsFor(design, fetch, 1);
    await memo.layoutsFor(design, fetch, 2);
    await memo.layoutsFor(design, fetch, 2);
    expect(fetch).toHaveBeenCalledTimes(2);
    expect(fetch.mock.calls[1][0]).toHaveLength(2);
  });

  it("기다리는 동안 버전이 바뀌면 옛 결과를 메모에 넣지 않는다", async () => {
    const memo = new LayoutMemo();
    const fetch = fakeFetch();
    const design = designOf([textEl("a", "가")]);
    const old = memo.layoutsFor(design, fetch, 1);
    await memo.layoutsFor(designOf([]), fetch, 2);
    await old;
    await memo.layoutsFor(design, fetch, 2);
    expect(fetch).toHaveBeenCalledTimes(2);
  });

  it("레이아웃 함수가 실패하면 그 원인을 그대로 올린다", async () => {
    const cause = new Error("E_TEXT_TOO_LONG");
    const fetch = vi.fn<LayoutFetch>().mockRejectedValue(cause);
    await expect(new LayoutMemo().layoutsFor(designOf([textEl("a", "가")]), fetch, 1)).rejects.toBe(cause);
  });
});

describe("fontFaces · useLayouts", () => {
  const added: { family: string; source: string; weight?: string }[] = [];
  let fail = false;

  beforeEach(() => {
    added.length = 0;
    fail = false;
    vi.stubGlobal(
      "FontFace",
      class {
        constructor(
          public family: string,
          public source: string,
          public descriptors: FontFaceDescriptors,
        ) {}
        load() {
          return fail ? Promise.reject(new Error("E_FONT_LOAD")) : Promise.resolve(this);
        }
      },
    );
    const add = (f: { family: string; source: string; descriptors: FontFaceDescriptors }) =>
      added.push({ family: f.family, source: f.source, weight: f.descriptors.weight });
    Object.defineProperty(document, "fonts", { value: { add }, configurable: true });
  });
  afterEach(() => vi.unstubAllGlobals());

  const fontUrlOf = (f: FontRef) => `popasset://localhost/fonts/${f.family}-${f.weight}.otf`;

  it("런의 패밀리·굵기마다 FontFace 를 한 번만 등록하고, 실패한 것은 다음에 다시 시도한다", async () => {
    const input = { content: "가", family: "pf-0123456789ab", weight: 700, size: 10, lineHeight: 1, width: 10, align: "left" as const };
    const layouts = { a: layoutOf(input), b: layoutOf(input) };
    fail = true;
    await expect(ensureFonts(layouts, fontUrlOf)).rejects.toThrow("E_FONT_LOAD");
    fail = false;
    await ensureFonts(layouts, fontUrlOf);
    await ensureFonts(layouts, fontUrlOf);
    expect(added).toEqual([{ family: "pf-0123456789ab", source: 'url("popasset://localhost/fonts/pf-0123456789ab-700.otf")', weight: "700" }]);
  });

  it("useLayouts: 글꼴 로드 뒤 레이아웃을 내고, 같은 시안은 다시 부르지 않으며 버전이 바뀌면 다시 부른다", async () => {
    const fetch = fakeFetch();
    const design = designOf([textEl("a", "훅 문구")]);
    const { result, rerender } = renderHook(({ v, d }) => useLayouts(d, { fetch, fontUrlOf, fontVersion: v }), {
      initialProps: { v: 100, d: design },
    });
    expect(result.current.layouts).toEqual({});
    await waitFor(() => expect(result.current.layouts.a).toBeDefined());
    expect(added.map((f) => f.family)).toContain("Pretendard");
    rerender({ v: 100, d: designOf([textEl("a", "훅 문구", { x: 9 })]) });
    await waitFor(() => expect(fetch).toHaveBeenCalledTimes(1));
    rerender({ v: 101, d: design });
    await waitFor(() => expect(fetch).toHaveBeenCalledTimes(2));
    expect(result.current.error).toBeNull();
  });

  it("useLayouts: 실패하면 레이아웃을 비우고 원인을 error 로 낸다", async () => {
    const cause = new Error("E_TEXT_TOO_LONG");
    const fetch = vi.fn<LayoutFetch>().mockRejectedValue(cause);
    const design = designOf([textEl("a", "실패 문구")]);
    const { result } = renderHook(() => useLayouts(design, { fetch, fontUrlOf, fontVersion: 200 }));
    await waitFor(() => expect(result.current.error).toBe(cause));
    expect(result.current.layouts).toEqual({});
  });

  /** 부를 때마다 멈춰 두고 손으로 끝내는 레이아웃 함수 대역(느린 ipc). */
  function slowFetch() {
    const calls: { resolve: () => void; reject: (e: unknown) => void }[] = [];
    const fetch = vi.fn<LayoutFetch>(
      (texts) => new Promise((res, reject) => calls.push({ resolve: () => res(texts.map((t) => layoutOf(t))), reject })),
    );
    return { fetch, calls };
  }
  const bytes = (s: string) => new TextEncoder().encode(s).length;
  const endOf = (layout?: TextLayout) => layout?.lines[0].textRange.end;
  const flush = () => new Promise((r) => setTimeout(r, 20));

  it("useLayouts: 시안이 바뀐 직후엔 옛 레이아웃·옛 오류를 내지 않는다", async () => {
    const { fetch, calls } = slowFetch();
    const { result, rerender } = renderHook(({ d }) => useLayouts(d, { fetch, fontUrlOf, fontVersion: 300 }), {
      initialProps: { d: designOf([textEl("a", "옛")]) },
    });
    await waitFor(() => expect(calls).toHaveLength(1));
    calls[0].resolve();
    await waitFor(() => expect(endOf(result.current.layouts.a)).toBe(bytes("옛")));
    rerender({ d: designOf([textEl("a", "새 문구가 더 길다")]) });
    expect(result.current.layouts).toEqual({});
    await waitFor(() => expect(calls).toHaveLength(2));
    const cause = new Error("E_TEXT_TOO_LONG");
    calls[1].reject(cause);
    await waitFor(() => expect(result.current.error).toBe(cause));
    rerender({ d: designOf([textEl("a", "다시")]) });
    expect(result.current).toEqual({ layouts: {}, error: null });
    await waitFor(() => expect(calls).toHaveLength(3));
    calls[2].resolve();
    await waitFor(() => expect(endOf(result.current.layouts.a)).toBe(bytes("다시")));
  });

  it("useLayouts: 느린 계산 중 시안을 두 번 바꾸면 마지막 결과만 남는다", async () => {
    const { fetch, calls } = slowFetch();
    const { result, rerender } = renderHook(({ d }) => useLayouts(d, { fetch, fontUrlOf, fontVersion: 400 }), {
      initialProps: { d: designOf([textEl("a", "첫째")]) },
    });
    rerender({ d: designOf([textEl("a", "둘째 문구")]) });
    rerender({ d: designOf([textEl("a", "셋째 문구는 길다")]) });
    await waitFor(() => expect(calls).toHaveLength(3));
    calls[2].resolve();
    await waitFor(() => expect(endOf(result.current.layouts.a)).toBe(bytes("셋째 문구는 길다")));
    calls[0].resolve();
    calls[1].resolve();
    await flush();
    expect(endOf(result.current.layouts.a)).toBe(bytes("셋째 문구는 길다"));
  });

  it("useLayouts: 언마운트 뒤 결과가 와도 상태를 바꾸지 않는다", async () => {
    const { fetch, calls } = slowFetch();
    const errors = vi.spyOn(console, "error");
    const design = designOf([textEl("a", "언마운트")]);
    let renders = 0;
    const { unmount } = renderHook(() => {
      renders++;
      return useLayouts(design, { fetch, fontUrlOf, fontVersion: 500 });
    });
    await waitFor(() => expect(calls).toHaveLength(1));
    const before = renders;
    unmount();
    calls[0].resolve();
    await flush();
    expect(renders).toBe(before);
    expect(errors).not.toHaveBeenCalled();
    errors.mockRestore();
  });

  it("useLayouts: fetch·fontUrlOf 를 렌더마다 새로 만들어도 렌더가 멈춘다", async () => {
    const fetch = fakeFetch();
    const design = designOf([textEl("a", "루프 없음")]);
    let renders = 0;
    const { result } = renderHook(() => {
      renders++;
      return useLayouts(design, { fetch: (t) => fetch(t), fontUrlOf: (f) => fontUrlOf(f), fontVersion: 600 });
    });
    await waitFor(() => expect(result.current.layouts.a).toBeDefined());
    const settled = renders;
    await flush();
    expect(renders).toBe(settled);
    expect(fetch).toHaveBeenCalledTimes(1);
  });
});
