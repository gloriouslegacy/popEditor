import type { Align, FontRef } from "../domain";
import { AppError, call, log } from "./invoke";

// shortcut: 폰트 크기 한계를 여기 둠, limits.json 에 바이트 한계가 생기면 그쪽으로 옮긴다.
const FONT_MAX_MB = 30;

/** `asset` = `popasset://` 뒤의 상대 키(예: `builtin-fonts/Pretendard-Regular.otf`). 파일 경로는 오지 않는다. */
export type FontFile = { weight: number; asset: string };

/** 백엔드 `FontFamilyDto`. `weights` 오름차순. */
export type FontFamily = { family: string; weights: number[]; source: "builtin" | "upload"; files: FontFile[] };

/** `conflict` = 같은 패밀리·굵기의 업로드 폰트가 있어 저장 안 함 — 확인 뒤 overwrite 로 다시 부른다. */
export type FontUploadResult = { status: "saved" | "conflict"; family: string; weight: number };

/** 내장·업로드 폰트 목록(F11). */
export const list = (): Promise<FontFamily[]> => call<FontFamily[]>("fonts_list");

/** TTF/OTF 업로드. 30MB 초과는 백엔드를 부르지 않고 E_FILE_SIZE 로 거부한다. */
export async function upload(file: File, overwrite = false): Promise<FontUploadResult> {
  if (file.size > FONT_MAX_MB * 1024 * 1024) {
    // 사전 입력 거부는 백엔드 로그가 없으므로 여기서 INFO 한 줄(D6-1). 파일 이름은 찍지 않는다.
    log.info("fonts_upload E_FILE_SIZE");
    throw new AppError("E_FILE_SIZE", "fonts_upload E_FILE_SIZE", { file: file.name, limit: String(FONT_MAX_MB) });
  }
  const body = new Uint8Array(await file.arrayBuffer());
  const headers: Record<string, string> = { "x-file-name": encodeURIComponent(file.name) };
  if (overwrite) headers["x-overwrite"] = "1";
  return call<FontUploadResult>("fonts_upload", body, { headers });
}

/** 업로드 폰트 삭제. 내장 폰트는 백엔드가 E_READONLY 로 거부. */
export const remove = (family: string, weight: number): Promise<null> => call<null>("fonts_delete", { family, weight });

/** 레이아웃 입력 한 요소(render `TextInput`, 요소 좌표계 px). `lineHeight` 는 size 배수. */
export type TextInput = { content: string; family: string; weight: number; size: number; lineHeight: number; width: number; align: Align };

/** render `TextLayout` 응답(serde camelCase). 범위는 content 의 UTF-8 바이트 위치, `fallback` = 대체 글꼴로 그린 글자 있음. */
export type ByteRange = { start: number; end: number };
export type LayoutGlyph = { id: number; cluster: number; xAdvance: number; xOffset: number; yOffset: number };
export type LayoutRun = { font: FontRef; textRange: ByteRange; width: number; glyphs: LayoutGlyph[] };
export type LayoutLine = { textRange: ByteRange; x: number; baselineY: number; width: number; runs: LayoutRun[] };
export type TextLayout = { lines: LayoutLine[]; contentHeight: number; fallback: boolean };

/** 텍스트 요소 묶음 → 같은 순서의 줄바꿈 결과(F8·F9, 편집기와 출력이 같은 함수). 하나라도 거부되면 전체가 AppError. */
export const layout = (texts: TextInput[]): Promise<TextLayout[]> => call<TextLayout[]>("fonts_layout", { texts });
