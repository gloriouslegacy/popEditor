import type { AssetInfo, ChatEntry, ChatProvider, Design, Preset, ProjectMeta } from "../domain";
import { call } from "./invoke";

/** 첨부 하나(백엔드 `Attachment`): tmp 자산 키 + 원래 파일 정보를 펼친 것. */
export type ProjectAttachment = { key: string } & AssetInfo;

/** 프로젝트 생성 요청(백엔드 `CreateRequest`). 화면이 jobs 결과·프리셋에서 모아 보내고 백엔드가 다시 검증한다. */
export type CreateRequest = {
  /** 시안을 만든 프리셋(복사본으로 저장). */
  preset: Preset;
  design: Design;
  /** 첨부 순서대로. */
  attachments: ProjectAttachment[];
  templateId: string | null;
  provider: string | null;
  /** 이름 기본값(앞 20자)의 원천. */
  prompt: string;
};

/** 재적용 결과(백엔드 `Opened`): 새 메타와 균일 맞춤한 시안. */
export type Opened = { meta: ProjectMeta; design: Design };

/** 목록 한 줄(백엔드 `ListItem`). meta 가 null 이면 손상(열 수 없음, 삭제만). */
export type ListItem = { id: string; meta: ProjectMeta | null };

/** 목록: 수정 시각 최신 순, 손상은 맨 뒤. project.json 만 읽는다(시안 없음). */
export const list = (): Promise<ListItem[]> => call<ListItem[]>("projects_list");

/** 열기(메타·시안). 없는 id 는 null, 손상은 E_FILE_BROKEN. */
export const open = (id: string): Promise<Opened | null> => call<Opened | null>("projects_open", { id });

/** 삭제(확인창 뒤). 그 프로젝트 폴더만 지운다. 없는 id 도 성공. */
export const remove = (id: string): Promise<null> => call<null>("projects_delete", { id });

/** 시안 카드 선택 → 새 프로젝트(F10). 첨부·쓰인 프리셋 로고를 프로젝트 폴더로 복사한다. `language` = 화면 언어. 빈 프롬프트일 때 기본 이름을 그 언어로 만든다(F14). */
export const create = (request: CreateRequest, language: "ko" | "en"): Promise<ProjectMeta> =>
  call<ProjectMeta>("projects_create", { request, language });

/** 자동 저장. 없는 id 는 null. */
export const saveDesign = (id: string, design: Design): Promise<ProjectMeta | null> =>
  call<ProjectMeta | null>("projects_save_design", { id, design });

/** 이름 변경(trim 뒤 1~60자, 파일명 규칙은 백엔드). 없는 id 는 null. */
export const rename = (id: string, name: string): Promise<ProjectMeta | null> => call<ProjectMeta | null>("projects_rename", { id, name });

/** 대화 기록과 되돌리기 가능 여부(백엔드 `HistoryReply`). */
export type History = { chat: ChatEntry[]; canUndo: boolean };

/** AI 수정 기록 한 건(백엔드 `EditRecord`, 평평한 태그 `result`). `ok` 만 before·after·summary, `failed` 는 code·message. */
export type EditRecord = { user: string; provider: ChatProvider } & (
  | { result: "ok"; before: Design; after: Design; summary: string }
  | { result: "failed"; code: string; message: string }
  | { result: "notApplied" }
);

/** 열 때 대화 기록(F7). 없는 id 는 null. */
export const history = (id: string): Promise<History | null> => call<History | null>("projects_history", { id });

/** AI 수정 결과 기록(성공·실패·취소·적용 안 함). 성공(변경 ≥1)만 undo·design 을 쓴다. 없는 id 는 null. */
export const recordEdit = (id: string, record: EditRecord): Promise<ProjectMeta | null> =>
  call<ProjectMeta | null>("projects_record_edit", { id, record });

/** 마지막 AI 수정 직전 시안으로 되돌림(1단계). 없는 id 는 null, 되돌릴 것 없음은 E_FORMAT. */
export const undo = (id: string): Promise<Design | null> => call<Design | null>("projects_undo", { id });

/** 최신 프리셋 다시 적용(확인창 뒤, `presets.get` 으로 받은 값). 없는 id 는 null. */
export const reapply = (id: string, preset: Preset): Promise<Opened | null> => call<Opened | null>("projects_reapply", { id, preset });
