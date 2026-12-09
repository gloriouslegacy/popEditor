import { AppError, call, log } from "./invoke";

// shortcut: 첨부 크기 한계(명세 F5: 이미지 20MB·PDF/.ai 50MB)를 여기 둠, limits.json 에 키가 생기면 그쪽으로 옮긴다.
const IMAGE_MAX_MB = 20;
const DOC_MAX_MB = 50;

/** 가져오기 결과(백엔드 `Imported`). `key` 가 null 이면 PDF/.ai 첫 페이지를 못 그려 참고만. */
export type Imported = { key: string | null; name: string; mime: string; w: number; h: number };

/**
 * 첨부 가져오기(F5) — tmp 에 보관하고 키를 받는다. 이미지 20MB·PDF/.ai 50MB 초과는 백엔드를 부르지 않고 E_FILE_SIZE.
 * 확장자가 pdf/ai 가 아니면 20MB 로 거른다(형식 판정은 백엔드).
 */
async function importFile(file: File): Promise<Imported> {
  const limit = /\.(pdf|ai)$/i.test(file.name) ? DOC_MAX_MB : IMAGE_MAX_MB;
  if (file.size > limit * 1024 * 1024) {
    // 사전 입력 거부는 백엔드 로그가 없으므로 여기서 INFO 한 줄(D6-1). 파일 이름은 찍지 않는다.
    log.info("assets_import E_FILE_SIZE");
    throw new AppError("E_FILE_SIZE", "assets_import E_FILE_SIZE", { file: file.name, limit: String(limit) });
  }
  const body = new Uint8Array(await file.arrayBuffer());
  return call<Imported>("assets_import", body, { headers: { "x-file-name": encodeURIComponent(file.name) } });
}
export { importFile as import };

/** tmp 첨부 비우기(생성 화면 이탈 때). */
export const clearTmp = (): Promise<null> => call<null>("assets_clear_tmp");

/** popasset 영역(design-format F3). project 는 `project/<프로젝트 id>`. */
export type AssetArea = "preset" | "fonts" | "builtin-fonts" | "tmp" | `project/${string}`;

const KEY = /^[0-9a-f]{64}\.(png|jpg|svg|ttf|otf)$/;
/** builtin-fonts 는 해시 키가 아니라 내장 파일 이름(`/`·`..` 없음). */
const BUILTIN_FILE = /^(?!.*\.\.)[A-Za-z0-9][A-Za-z0-9._-]{0,99}\.(otf|ttf)$/;

/**
 * 화면 표시용 자산 URL(design-format F4). Windows WebView2 는 `http://popasset.localhost/…`, 그 밖은 `popasset://localhost/…`.
 * 영역·키를 인코딩하지 않는다(convertFileSrc 는 `/` 를 %2F 로 바꿔 404). 키 형식 밖이면 E_FORMAT 으로 던진다.
 */
export function assetUrl(area: AssetArea, key: string): string {
  if (!(area === "builtin-fonts" ? BUILTIN_FILE : KEY).test(key)) throw new AppError("E_FORMAT", "assetUrl E_FORMAT", { field: "key", example: "sha256.png" });
  const base = navigator.userAgent.includes("Windows") ? "http://popasset.localhost" : "popasset://localhost";
  return `${base}/${area}/${key}`;
}
