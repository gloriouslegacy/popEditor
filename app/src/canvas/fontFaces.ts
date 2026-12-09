// canvas/fontFaces: 레이아웃 런의 글꼴을 FontFace 로 등록(render.md R3·R5). 주소 조립은 부르는 쪽(`urlOf`).
import type { FontRef } from "../domain";
import type { Layouts } from "./DesignView";

/** 글꼴 → popasset 주소(내장 `builtin-fonts/…`·업로드 `fonts/…`). */
export type FontUrlOf = (font: FontRef) => string;

/** 패밀리·굵기마다 한 번만 내려받는다. 실패한 것은 지워 다음 호출이 다시 시도한다. */
const loaded = new Map<string, Promise<void>>();

/** 레이아웃 런이 쓰는 글꼴을 모두 등록하고 로드가 끝나면 끝난다(R3: 로드 뒤에 텍스트를 그림). */
export async function ensureFonts(layouts: Layouts, urlOf: FontUrlOf): Promise<void> {
  const fonts = new Map<string, FontRef>();
  for (const layout of Object.values(layouts)) {
    for (const line of layout?.lines ?? []) for (const { font } of line.runs) fonts.set(`${font.weight}|${font.family}`, font);
  }
  await Promise.all([...fonts].map(([key, font]) => load(key, font, urlOf)));
}

function load(key: string, font: FontRef, urlOf: FontUrlOf): Promise<void> {
  let done = loaded.get(key);
  if (!done) {
    const face = new FontFace(font.family, `url(${JSON.stringify(urlOf(font))})`, { weight: String(font.weight) });
    done = face.load().then((f) => void document.fonts.add(f));
    // 복구: 실패한 등록을 지워 재시도를 막지 않는다. 오류 자체는 await 하는 쪽으로 그대로 간다.
    done.catch(() => loaded.delete(key));
    loaded.set(key, done);
  }
  return done;
}
