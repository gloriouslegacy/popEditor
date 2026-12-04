import { call } from "./invoke";

/** `asset` = `popasset://` 뒤의 상대 키(예: `builtin-fonts/Pretendard-Regular.otf`). 파일 경로는 오지 않는다. */
export type FontFile = { weight: number; asset: string };

/** 백엔드 `FontFamilyDto`. `weights` 오름차순. 업로드 출처는 E6b. */
export type FontFamily = { family: string; weights: number[]; source: "builtin"; files: FontFile[] };

/** 내장(과 이후 업로드) 폰트 목록(F11). */
export const list = (): Promise<FontFamily[]> => call<FontFamily[]>("fonts_list");
