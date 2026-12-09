import type { Design, Preset } from "../domain";
import type { AssetInfo } from "../domain/gen/AssetInfo";
import type { ProjectMeta } from "../domain/gen/ProjectMeta";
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

/** 시안 카드 선택 → 새 프로젝트(F10). 첨부·쓰인 프리셋 로고를 프로젝트 폴더로 복사한다. */
export const create = (request: CreateRequest): Promise<ProjectMeta> => call<ProjectMeta>("projects_create", { request });

/** 자동 저장. 없는 id 는 null. */
export const saveDesign = (id: string, design: Design): Promise<ProjectMeta | null> =>
  call<ProjectMeta | null>("projects_save_design", { id, design });

/** 이름 변경(trim 뒤 1~60자, 파일명 규칙은 백엔드). 없는 id 는 null. */
export const rename = (id: string, name: string): Promise<ProjectMeta | null> => call<ProjectMeta | null>("projects_rename", { id, name });

/** 최신 프리셋 다시 적용(확인창 뒤, `presets.get` 으로 받은 값). 없는 id 는 null. */
export const reapply = (id: string, preset: Preset): Promise<Opened | null> => call<Opened | null>("projects_reapply", { id, preset });
