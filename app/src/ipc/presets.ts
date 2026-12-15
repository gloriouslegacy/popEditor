import type { Preset } from "../domain";
import { AppError, call, log } from "./invoke";

// shortcut: 로고 크기 한계를 여기 둠, limits.json 에 바이트 한계가 생기면 그쪽으로 옮긴다.
const LOGO_MAX_MB = 10;

/** 목록 한 줄(F3 출력: 이름·해상도·방향). 방향은 백엔드가 w·h 로 계산. */
export type PresetSummary = { id: string; name: string; w: number; h: number; orientation: "landscape" | "portrait" | "square" };

/** 저장은 허용하는 경고(F3). 화면 문구는 카탈로그 `code` + params. */
export type Warning = { code: "W_TILE_UNEVEN" | "W_PDF_PAGE_TOO_LARGE"; params: Record<string, string> };

export type SaveResult = { preset: Preset; warnings: Warning[] };

export type ValidateResult = {
  errors: { code: string; message: string; params: Record<string, string> }[];
  warnings: Warning[];
  fileNameExample: string | null;
};

/** `key` = `popasset://` 뒤의 상대 키. */
export type LogoResult = { key: string };

export const list = (): Promise<PresetSummary[]> => call<PresetSummary[]>("presets_list");

export const get = (id: string): Promise<Preset | null> => call<Preset | null>("presets_get", { id });

/** `preset.id` 가 비어 있으면 새로 만든다. */
export const save = (preset: Preset): Promise<SaveResult> => call<SaveResult>("presets_save", { preset });

/** `language` = 화면 언어. 복사본 이름 접미사를 그 언어로 만든다(F14). */
export const duplicate = (id: string, language: "ko" | "en"): Promise<SaveResult | null> =>
  call<SaveResult | null>("presets_duplicate", { id, language });

export const remove = (id: string): Promise<null> => call<null>("presets_delete", { id });

export const validate = (preset: Preset): Promise<ValidateResult> => call<ValidateResult>("presets_validate", { preset });

/** 로고 PNG/SVG 업로드. 10MB 초과는 백엔드를 부르지 않고 E_FILE_SIZE 로 거부한다. */
export async function addLogo(file: File): Promise<LogoResult> {
  if (file.size > LOGO_MAX_MB * 1024 * 1024) {
    // 사전 입력 거부는 백엔드 로그가 없으므로 여기서 INFO 한 줄(D6-1). 파일 이름은 찍지 않는다.
    log.info("presets_add_logo E_FILE_SIZE");
    throw new AppError("E_FILE_SIZE", "presets_add_logo E_FILE_SIZE", { file: file.name, limit: String(LOGO_MAX_MB) });
  }
  const body = new Uint8Array(await file.arrayBuffer());
  return call<LogoResult>("presets_add_logo", body, { headers: { "x-file-name": encodeURIComponent(file.name) } });
}
