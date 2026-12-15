import type { Design } from "../domain";
import { call } from "./invoke";

/** 갤러리 한 칸(백엔드 `TemplateItem`). 방향은 기준 캔버스로 계산, `builtin` = 기본 10종(삭제 불가). */
export type TemplateItem = { id: string; name: string; orientation: "landscape" | "portrait" | "square"; builtin: boolean; design: Design };

/** 기본 10종(세로 5 → 가로 5) 다음 내 템플릿(이름순)(F4). 손상 파일은 빠진다. */
export const list = (): Promise<TemplateItem[]> => call<TemplateItem[]>("templates_list");

/** 시안을 새 내 템플릿으로 저장(늘 새 id). 이름 1~40 은 백엔드가 검사. `language` = 자리표시 글을 만들 화면 언어(F14). */
export const save = (name: string, design: Design, language: "ko" | "en"): Promise<TemplateItem> =>
  call<TemplateItem>("templates_save", { name, design, language });

/** 내 템플릿 삭제. 기본 템플릿은 E_READONLY, 없는 id 는 성공. */
export const remove = (id: string): Promise<null> => call<null>("templates_delete", { id });
