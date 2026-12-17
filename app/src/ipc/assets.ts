import { limits } from "../domain";
import { AppError, call, log } from "./invoke";

const MB = 1024 * 1024;

/** 가져오기 결과(백엔드 `Imported`). `key` 가 null 이면 PDF/.ai 첫 페이지를 못 그려 참고만. */
export type Imported = { key: string | null; name: string; mime: string; w: number; h: number };

/**
 * 첨부 가져오기(F5) — tmp 에 보관하고 키를 받는다. 이미지 20MB·PDF/.ai 50MB 초과는 백엔드를 부르지 않고 E_FILE_SIZE.
 * 확장자가 pdf/ai 가 아니면 20MB 로 거른다(형식 판정은 백엔드).
 */
async function importFile(file: File): Promise<Imported> {
  const max = /\.(pdf|ai)$/i.test(file.name) ? limits.attachmentPdfMaxBytes : limits.attachmentImageMaxBytes;
  if (file.size > max) {
    // 사전 입력 거부는 백엔드 로그가 없으므로 여기서 INFO 한 줄(D6-1). 파일 이름은 찍지 않는다.
    log.info("assets_import E_FILE_SIZE");
    throw new AppError("E_FILE_SIZE", "assets_import E_FILE_SIZE", { file: file.name, limit: String(max / MB) });
  }
  const body = new Uint8Array(await file.arrayBuffer());
  return call<Imported>("assets_import", body, { headers: { "x-file-name": encodeURIComponent(file.name) } });
}
export { importFile as import };

/** 클립보드 붙여넣기 결과(백엔드 `Pasted`). errors 는 파일마다 거부(백엔드 AppError 모양), empty = 붙일 것 없음. */
export type Pasted = {
  added: Imported[];
  errors: { code: string; message: string; params: Record<string, string> }[];
  empty: boolean;
  nextIndex: number;
};

/**
 * 클립보드 첨부(F5) — 백엔드가 OS 클립보드를 직접 읽는다. remaining 0~첨부 상한, nextIndex = 다음 `붙여넣은 이미지 <n>` 번호(≥1).
 * `language` = 화면 언어. 붙여넣은 이미지 기본 이름을 그 언어로 만든다(F14).
 */
export const paste = (remaining: number, nextIndex: number, language: "ko" | "en"): Promise<Pasted> =>
  call<Pasted>("assets_paste", { remaining, nextIndex, language });

/** tmp 첨부 비우기(생성 화면 이탈 때). */
export const clearTmp = (): Promise<null> => call<null>("assets_clear_tmp");

/** tmp 첨부 중 `keep` 키만 남기고 지운다(F19). 개수(≤50)·키 형식은 백엔드가 검사하고, 어긋나면 하나도 지우지 않는다. */
export const retainTmp = (keep: string[]): Promise<null> => call<null>("assets_retain_tmp", { keep });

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
