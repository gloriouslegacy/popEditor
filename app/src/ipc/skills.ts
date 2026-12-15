import { limits } from "../domain";
import { AppError, call, log } from "./invoke";

const MB = 1024 * 1024;

export type SkillWhen = "auto" | "manual";
export type SkillWhere = "generate" | "edit";

/** 목록 한 줄(백엔드 `SkillRow`). 기본 스킬은 `titleKey`·`descriptionKey` 로 화면 언어의 글을 만든다(F14). */
export type SkillRow = {
  name: string;
  title: string;
  titleKey?: string;
  description: string;
  descriptionKey?: string;
  when: SkillWhen;
  where: SkillWhere[];
  enabled: boolean;
  builtin: boolean;
  bodyBytes: number;
};

/** 편집 폼·복제용: 목록 줄 + 본문(백엔드 `SkillDoc`). */
export type SkillDoc = SkillRow & { body: string };

/** 저장 폼 값(백엔드 `SkillInput`). `original` = 편집 중인 스킬 이름(새로 만들기·복제는 없음). */
export type SkillInput = {
  original?: string | null;
  name: string;
  title: string;
  description: string;
  body: string;
  when: SkillWhen;
  where: SkillWhere[];
  overwrite: boolean;
};

/** `exists` = 같은 이름의 내 스킬이 있어 아무것도 쓰지 않음 — 확인 뒤 overwrite 로 다시 부른다. */
export type SaveOutcome = { status: "saved" | "exists"; row?: SkillRow };

/** 가져오기 결과(백엔드 `ImportResult`). `exists` 면 `text` 를 확인 뒤 `importText(text, true)` 로 다시 보낸다.
 * `skipped` = 가져오지 않은 파일 수, `fixed` = 고쳐 받은 칸이 있음. 대화상자 취소는 결과 대신 null. */
export type ImportResult = {
  status: "saved" | "exists";
  name: string;
  row?: SkillRow;
  text?: string;
  skipped: number;
  fixed: boolean;
};

/** `file` = 저장한 파일 이름(폴더 없이). 대화상자 취소는 결과 대신 null. */
export type ExportResult = { status: "saved"; file: string };

/** 기본 4종 다음 내 스킬(이름순). 손상된 내 스킬은 빠진다(F15). */
export const list = (): Promise<SkillRow[]> => call<SkillRow[]>("skills_list");

/** 스킬 하나(기본 포함). 없으면 null. */
export const get = (name: string): Promise<SkillDoc | null> => call<SkillDoc | null>("skills_get", { name });

/** 새로 만들기·편집·이름 바꾸기·덮어쓰기. 칸 검사는 백엔드(저장 경계). */
export const save = (skill: SkillInput): Promise<SaveOutcome> => call<SaveOutcome>("skills_save", { skill });

/** 내 스킬 삭제. 기본 스킬은 E_READONLY, 없는 이름은 성공. */
export const remove = (name: string): Promise<null> => call<null>("skills_delete", { name });

/** 켜기·끄기. 없으면 null. */
export const setEnabled = (name: string, enabled: boolean): Promise<SkillRow | null> =>
  call<SkillRow | null>("skills_set_enabled", { name, enabled });

/** 백엔드가 폴더 대화상자를 연다(경로는 오가지 않음). */
export const importFolder = (overwrite = false): Promise<ImportResult | null> =>
  call<ImportResult | null>("skills_import_folder", { overwrite });

/** 백엔드가 `.zip` 파일 대화상자를 연다. */
export const importZip = (overwrite = false): Promise<ImportResult | null> =>
  call<ImportResult | null>("skills_import_zip", { overwrite });

/** 붙여넣은 SKILL.md 글을 raw UTF-8 본문으로 보낸다. 2MB 초과는 백엔드를 부르지 않고 E_FILE_SIZE. */
export async function importText(text: string, overwrite = false): Promise<ImportResult> {
  const body = new TextEncoder().encode(text);
  const max = limits.skillPasteMaxBytes;
  if (body.length > max) {
    // 사전 입력 거부는 백엔드 로그가 없으므로 여기서 INFO 한 줄(D6-1). 글은 찍지 않는다.
    log.info("skills_import_text E_FILE_SIZE");
    throw new AppError("E_FILE_SIZE", "skills_import_text E_FILE_SIZE", { file: "SKILL.md", limit: String(max / MB) });
  }
  return call<ImportResult>("skills_import_text", body, { headers: { "x-overwrite": overwrite ? "1" : "0" } });
}

/** 공개 깃허브 스킬 폴더 링크에서 SKILL.md 만 받는다. 형식 검사는 백엔드. */
export const importLink = (link: string, overwrite = false): Promise<ImportResult | null> =>
  call<ImportResult | null>("skills_import_link", { link, overwrite });

/** 저장 대화상자 → `<이름>.zip`. `language` = 기본 스킬 제목·설명 글을 고를 화면 언어(F14). */
const exportSkill = (name: string, language: "ko" | "en"): Promise<ExportResult | null> =>
  call<ExportResult | null>("skills_export", { name, language });

export { exportSkill as export };
