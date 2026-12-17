// canvas/fontDeps: 폰트 목록 → 레이아웃 의존(render.md R5). 목록·레이아웃·주소 함수는 부르는 쪽(features → ipc)이 넘긴다.
import { useEffect, useMemo, useRef, useState } from "react";
import type { FontRef } from "../domain";
import type { FontUrlOf } from "./fontFaces";
import type { LayoutDeps, LayoutFetch } from "./layoutMemo";

/** 폰트 목록 한 항목(ipc `fonts.FontFamily` 에서 쓰는 칸만). `asset` = `<영역>/<파일>`. */
export type FontListItem = { family: string; source: "builtin" | "upload"; files: readonly { weight: number; asset: string }[] };

/** 내장(대체 폰트 Pretendard·Noto Sans KR 포함)은 builtin-fonts, 업로드는 fonts. */
export type FontArea = "builtin-fonts" | "fonts";

export type FontSource = {
  /** 예: ipc `fonts.list`. 거부값은 그대로 fetch 의 거부값이 된다 — 로그·AppError 변환은 이 함수 안에서. */
  list: () => Promise<readonly FontListItem[]>;
  /** 예: ipc `fonts.layout`. */
  layout: LayoutFetch;
  /** 예: ipc `assetUrl`. */
  assetUrl: (area: FontArea, key: string) => string;
};

type FontList = readonly FontListItem[];

/** 같은 폰트 파일 목록이면 같은 수 — 화면을 다시 열어도 앱 전체 레이아웃 메모가 남는다. */
function versionOf(list: FontList): number {
  let h = 0;
  for (const ch of list.flatMap((f) => f.files.map((x) => x.asset)).join("|")) h = (Math.imul(h, 31) + ch.charCodeAt(0)) | 0;
  return h;
}

/** 런 글꼴 → 자산 주소. 목록에 없거나 영역이 다른 주소는 거부 — 부르는 쪽이 글꼴 로드 실패로 남긴다. */
const urlOfList =
  (list: FontList, assetUrl: FontSource["assetUrl"]): FontUrlOf =>
  ({ family, weight }: FontRef): string => {
    const fam = list.find((f) => f.family === family);
    const area: FontArea = fam?.source === "builtin" ? "builtin-fonts" : "fonts";
    const asset = fam?.files.find((f) => f.weight === weight)?.asset;
    if (!asset?.startsWith(`${area}/`)) throw new Error(`font not listed weight=${weight}`);
    return assetUrl(area, asset.slice(area.length + 1));
  };

/**
 * 화면 공용 레이아웃 의존(`useLayouts` 인자). source 는 처음 값만 쓴다(렌더마다 새 객체여도 다시 읽지 않음).
 * 폰트 목록을 받기 전에는 null. 목록을 못 읽으면 fetch 가 그 오류로 거부해 글자 없이 도형만 그린다.
 * `reload()` = 내 폰트가 바뀐 뒤(업로드·PC 복사) 목록을 다시 읽는다. 실패면 앞 목록을 두고 그 오류로 거부, 겹치면 마지막 호출만 반영.
 */
export function useFontDeps(source: FontSource): (LayoutDeps & { reload: () => Promise<void> }) | null {
  const [{ list, layout, assetUrl }] = useState(source);
  const [loaded, setLoaded] = useState<{ fonts: FontList } | { error: unknown } | null>(null);
  const seq = useRef(0);

  useEffect(() => {
    list().then(
      (fonts) => setLoaded({ fonts }),
      (error: unknown) => setLoaded({ error }),
    );
  }, [list]);

  return useMemo(() => {
    if (!loaded) return null;
    const reload = () => {
      const n = ++seq.current;
      return list().then((fonts) => void (n === seq.current && setLoaded({ fonts })));
    };
    if ("error" in loaded) {
      const { error } = loaded;
      return { fetch: () => Promise.reject(error), fontUrlOf: urlOfList([], assetUrl), fontVersion: versionOf([]), reload };
    }
    return { fetch: layout, fontUrlOf: urlOfList(loaded.fonts, assetUrl), fontVersion: versionOf(loaded.fonts), reload };
  }, [loaded, list, layout, assetUrl]);
}
