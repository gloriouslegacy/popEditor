import { describe, expect, it, vi } from "vitest";
import { renderHook, waitFor } from "@testing-library/react";
import { useFontDeps, type FontSource } from ".";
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
