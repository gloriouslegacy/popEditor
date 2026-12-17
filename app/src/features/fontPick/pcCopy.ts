import type { FontRef } from "../../domain";
import { asAppError, fonts } from "../../ipc";
import type { FontPick } from "./FontPicker";

/**
 * PC 폰트 고름을 실제로 쓰는 순간(편집기 적용·브랜드 킷 저장) 부른다(F20). `pcId` 가 있으면 데이터 폴더로 복사하고
 * 백엔드가 준 `내 폰트` 값을 돌려준다 — 이미 복사된 패밀리·굵기는 백엔드가 복사 없이 성공. 실패는 AppError 로 던지고 안내는 부른 쪽 몫.
 */
export async function ensureCopied(pick: FontPick): Promise<FontRef> {
  if (!pick.pcId) return pick;
  return fonts.copyPc(pick.pcId).catch((e: unknown) => {
    throw asAppError(e, "fonts_copy_pc", "fontPick");
  });
}
