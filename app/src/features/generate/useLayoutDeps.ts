import { useEffect, useMemo, useState } from "react";
import type { LayoutDeps } from "../../canvas";
import type { FontRef } from "../../domain";
import { assetUrl, fonts, log, toAppError, type AppError } from "../../ipc";

type FontList = fonts.FontFamily[];

/** 같은 폰트 파일 목록이면 같은 수 — 화면을 다시 열어도 앱 전체 레이아웃 메모가 남는다. */
function versionOf(list: FontList): number {
  let h = 0;
  for (const ch of list.flatMap((f) => f.files.map((x) => x.asset)).join("|")) h = (Math.imul(h, 31) + ch.charCodeAt(0)) | 0;
  return h;
}

/** 런 글꼴 → popasset 주소. 내장(대체 폰트 Pretendard·Noto Sans KR 포함)은 builtin-fonts, 업로드는 fonts 영역. */
const urlOfList =
  (list: FontList) =>
  ({ family, weight }: FontRef): string => {
    const fam = list.find((f) => f.family === family);
    const area = fam?.source === "builtin" ? "builtin-fonts" : "fonts";
    const asset = fam?.files.find((f) => f.weight === weight)?.asset;
    // 목록에 없거나 영역이 다른 주소는 거부 — 썸네일 쪽이 글꼴 로드 실패로 남긴다.
    if (!asset?.startsWith(`${area}/`)) throw new Error(`font not listed weight=${weight}`);
    return assetUrl(area, asset.slice(area.length + 1));
  };

/**
 * 썸네일·결과 카드가 같이 쓰는 레이아웃 의존(canvas `useLayouts`). fetch = ipc fonts.layout, 폰트 주소는 fonts.list 로 조립.
 * 폰트 목록을 받기 전에는 null. 목록을 못 읽으면 fetch 가 그 오류로 거부해 글자 없이 도형만 그린다.
 */
export function useLayoutDeps(): LayoutDeps | null {
  const [loaded, setLoaded] = useState<{ list: FontList } | { error: AppError } | null>(null);

  // 백엔드 오류는 백엔드가 이미 남긴다. AppError 가 아닌 값(버그)만 E_IPC 로 앱 로그에 한 줄(D6-1).
  useEffect(() => {
    fonts
      .list()
      .then((list) => setLoaded({ list }))
      .catch((e: unknown) => {
        const error = toAppError(e, "fonts_list");
        if (error !== e) log.error("generate fonts_list E_IPC");
        setLoaded({ error });
      });
  }, []);

  return useMemo(() => {
    if (!loaded) return null;
    if ("error" in loaded) {
      const { error } = loaded;
      return { fetch: () => Promise.reject(error), fontUrlOf: urlOfList([]), fontVersion: versionOf([]) };
    }
    return { fetch: fonts.layout, fontUrlOf: urlOfList(loaded.list), fontVersion: versionOf(loaded.list) };
  }, [loaded]);
}
