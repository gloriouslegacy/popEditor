import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, renderHook, waitFor } from "@testing-library/react";
import type { Design } from "../domain";
import { useFontDeps, useLayouts, type FontSource, type LayoutDeps, type LayoutFetch } from ".";
import type { FontListItem } from "./fontDeps";

/** features/generate screen.test 의 useLayoutDeps 목록과 같은 것. */
const FONTS: FontListItem[] = [
  { family: "Pretendard", source: "builtin", files: [{ weight: 400, asset: "builtin-fonts/Pretendard-Regular.otf" }, { weight: 700, asset: "builtin-fonts/Pretendard-Bold.otf" }] },
  { family: "Noto Sans KR", source: "builtin", files: [{ weight: 400, asset: "builtin-fonts/NotoSansKR-Regular.otf" }] },
  { family: "브랜드체", source: "upload", files: [{ weight: 400, asset: `fonts/${"a".repeat(64)}.ttf` }] },
];

/** ipc 대역: 주소는 ipc `assetUrl`(Windows 밖) 모양, 레이아웃은 부르지 않는다. */
const sourceOf = (list: FontSource["list"]): FontSource => ({
  list,
  layout: vi.fn(),
  assetUrl: (area, key) => `popasset://localhost/${area}/${key}`,
});

async function depsOf(source: FontSource) {
  const { result, unmount } = renderHook(() => useFontDeps(source));
  expect(result.current).toBeNull();
  await waitFor(() => expect(result.current).not.toBeNull());
  unmount();
  return result.current!;
}

describe("useFontDeps", () => {
  it("목록 전엔 null, 받으면 layout·내장(대체 폰트 포함)·업로드 주소를 쓴다(useLayoutDeps 와 같은 주소)", async () => {
    const source = sourceOf(() => Promise.resolve(FONTS));
    const deps = await depsOf(source);
    expect(deps.fetch).toBe(source.layout);
    expect(deps.fontUrlOf({ family: "Pretendard", weight: 700 })).toBe("popasset://localhost/builtin-fonts/Pretendard-Bold.otf");
    expect(deps.fontUrlOf({ family: "Noto Sans KR", weight: 400 })).toBe("popasset://localhost/builtin-fonts/NotoSansKR-Regular.otf");
    expect(deps.fontUrlOf({ family: "브랜드체", weight: 400 })).toBe(`popasset://localhost/fonts/${"a".repeat(64)}.ttf`);
    expect(() => deps.fontUrlOf({ family: "Pretendard", weight: 500 })).toThrow();
    expect(() => deps.fontUrlOf({ family: "없는 글꼴", weight: 400 })).toThrow();
  });

  it("영역과 다른 자산 주소는 거부한다", async () => {
    const wrong: FontListItem[] = [{ family: "섞인 글꼴", source: "upload", files: [{ weight: 400, asset: "builtin-fonts/Pretendard-Regular.otf" }] }];
    const deps = await depsOf(sourceOf(() => Promise.resolve(wrong)));
    expect(() => deps.fontUrlOf({ family: "섞인 글꼴", weight: 400 })).toThrow();
  });

  it("fontVersion 은 useLayoutDeps 와 같은 값이다(같은 목록 = 같은 수, 목록이 바뀌면 바뀜)", async () => {
    // 기대값은 features 의 useLayoutDeps versionOf 로 같은 목록을 계산한 수.
    expect((await depsOf(sourceOf(() => Promise.resolve(FONTS)))).fontVersion).toBe(393625473);
    expect((await depsOf(sourceOf(() => Promise.resolve(FONTS)))).fontVersion).toBe(393625473);
    expect((await depsOf(sourceOf(() => Promise.resolve(FONTS.slice(0, 2))))).fontVersion).toBe(-459076770);
  });

  it("목록을 못 읽으면 fetch 가 그 오류로 거부하고 주소는 모두 거부한다", async () => {
    const err = new Error("E_DATA_DIR");
    const deps = await depsOf(sourceOf(() => Promise.reject(err)));
    await expect(deps.fetch([])).rejects.toBe(err);
    expect(deps.fontVersion).toBe(0);
    expect(() => deps.fontUrlOf({ family: "Pretendard", weight: 400 })).toThrow();
  });

  describe("reload — 내 폰트가 바뀐 뒤(업로드·PC 복사, T20.3)", () => {
    const NEW: FontListItem = { family: "Arial MT", source: "upload", files: [{ weight: 400, asset: `fonts/${"b".repeat(64)}.ttf` }] };
    const design = {
      canvas: { w: 100, h: 100, background: "#ffffff" },
      elements: [{ id: "t1", kind: "text", x: 0, y: 0, w: 90, h: 20, rotation: 0, text: "A", font: { family: NEW.family, weight: 400 }, size: 10, color: "#000000", align: "left", lineHeight: 1.2 }],
    } as Design;
    const layout = vi.fn<LayoutFetch>(async (texts) =>
      texts.map(({ family, weight }) => {
        const range = { start: 0, end: 1 };
        const run = { font: { family, weight }, textRange: range, width: 10, glyphs: [] };
        return { lines: [{ textRange: range, x: 0, baselineY: 8, width: 10, runs: [run] }], contentHeight: 12, fallback: false };
      }),
    );
    const WAIT: LayoutDeps = { fetch: () => new Promise(() => {}), fontUrlOf: () => "", fontVersion: -1 };

    beforeEach(() => {
      vi.stubGlobal(
        "FontFace",
        class {
          load() {
            return Promise.resolve(this);
          }
        },
      );
      Object.defineProperty(document, "fonts", { value: { add: vi.fn() }, configurable: true });
    });
    afterEach(() => vi.unstubAllGlobals());

    function mount(list: FontSource["list"]) {
      return renderHook(() => {
        const deps = useFontDeps({ ...sourceOf(list), layout });
        return { deps, out: useLayouts(design, deps ?? WAIT) };
      }).result;
    }

    it("목록에 없던 패밀리는 레이아웃 오류, 다시 읽으면 새 버전으로 정상 계산한다", async () => {
      const list = vi.fn<FontSource["list"]>().mockResolvedValueOnce(FONTS).mockResolvedValue([...FONTS, NEW]);
      const result = mount(list);
      await waitFor(() => expect(result.current.out.error).toEqual(new Error("font not listed weight=400")));
      const before = result.current.deps!.fontVersion;
      await act(() => result.current.deps!.reload());
      await waitFor(() => expect(result.current.out.layouts.t1).toBeDefined());
      expect(result.current.out.error).toBeNull();
      expect(result.current.deps!.fontVersion).not.toBe(before);
      expect(result.current.deps!.fontUrlOf({ family: NEW.family, weight: 400 })).toBe(`popasset://localhost/fonts/${"b".repeat(64)}.ttf`);
    });

    it("다시 읽기 실패면 앞 목록을 두고 그 오류로 거부한다", async () => {
      const err = new Error("E_DATA_DIR");
      const result = mount(vi.fn<FontSource["list"]>().mockResolvedValueOnce(FONTS).mockRejectedValue(err));
      await waitFor(() => expect(result.current.deps).not.toBeNull());
      const before = result.current.deps!;
      await act(() => expect(before.reload()).rejects.toBe(err));
      expect(result.current.deps).toBe(before);
    });

    it("겹친 다시 읽기는 마지막 호출의 목록만 남는다", async () => {
      let late!: (fonts: FontListItem[]) => void;
      const list = vi
        .fn<FontSource["list"]>()
        .mockResolvedValueOnce(FONTS)
        .mockReturnValueOnce(new Promise((r) => (late = r)))
        .mockResolvedValue([...FONTS, NEW]);
      const result = mount(list);
      await waitFor(() => expect(result.current.deps).not.toBeNull());
      const first = result.current.deps!.reload();
      await act(() => result.current.deps!.reload());
      await act(async () => {
        late(FONTS);
        await first;
      });
      expect(result.current.deps!.fontUrlOf({ family: NEW.family, weight: 400 })).toBe(`popasset://localhost/fonts/${"b".repeat(64)}.ttf`);
    });
  });

  it("렌더마다 새 source 를 넘겨도 목록은 한 번만 읽는다", async () => {
    const list = vi.fn(() => Promise.resolve(FONTS));
    const { result, rerender } = renderHook(() => useFontDeps(sourceOf(list)));
    await waitFor(() => expect(result.current).not.toBeNull());
    const first = result.current;
    rerender();
    expect(result.current).toBe(first);
    expect(list).toHaveBeenCalledTimes(1);
  });
});
