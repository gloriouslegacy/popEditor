import type { DesignWarning, OutputFormat } from "../domain";
import { call } from "./invoke";

/** 저장 폴더(백엔드 `ExportFolder`). `reverted` = 마지막 폴더가 없어져 기본 폴더로 되돌림(F9, 화면에 보임). */
export type ExportFolder = { path: string; reverted: boolean };

/** 출력 창 초기값(백엔드 `ExportPrep`). formats·dpi·jpgQuality 는 프리셋 기본값, warnings 는 시안 경고. */
export type ExportPrep = {
  name: string;
  w: number;
  h: number;
  formats: OutputFormat[];
  dpi: number;
  jpgQuality: number;
  folder: ExportFolder;
  warnings: DesignWarning[];
};

/** 출력 창 열 때. 없는 id 는 null, 손상은 E_FILE_BROKEN. */
export const prepare = (projectId: string): Promise<ExportPrep | null> => call<ExportPrep | null>("export_prepare", { projectId });

/** 폴더 고르기(대화상자는 백엔드). 고르면 설정에 저장, 취소는 null. */
export const pickFolder = (): Promise<ExportFolder | null> => call<ExportFolder | null>("export_pick_folder");

/** 설정의 저장 폴더를 OS 파일 관리자로 연다(경로 인자 없음). */
export const openFolder = (): Promise<void> => call<void>("export_open_folder");
