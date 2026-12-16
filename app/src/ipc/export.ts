import type { DesignWarning, OutputFormat } from "../domain";
import { call, type AppError } from "./invoke";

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

/** 내보내기 결과(백엔드 `ExportDone`). 실패한 형식이 있어도 이미 쓴 파일은 `files` 에 남는다(F9). `error` 는 백엔드 직렬화 모양 그대로. */
export type ExportDone = {
  files: { name: string; bytes: number }[];
  failures: { format: OutputFormat; error: Pick<AppError, "code" | "message" | "params"> }[];
  designWarnings: DesignWarning[];
  warnings: { code: "W_FONT_FALLBACK" | "W_SVG_TEXT_FONT" | "W_FONT_OUTLINED"; params: { font?: string } }[];
};

/** 출력 창 열 때. 없는 id 는 null, 손상은 E_FILE_BROKEN. */
export const prepare = (projectId: string): Promise<ExportPrep | null> => call<ExportPrep | null>("export_prepare", { projectId });

/** 폴더 고르기(대화상자는 백엔드). 고르면 설정에 저장, 취소는 null. */
export const pickFolder = (): Promise<ExportFolder | null> => call<ExportFolder | null>("export_pick_folder");

/** 설정의 저장 폴더를 OS 파일 관리자로 연다(경로 인자 없음). */
export const openFolder = (): Promise<void> => call<void>("export_open_folder");

/** 지금 출력 폴더에 고른 형식으로 쓴다. 없는 id 는 null, 인자 검사는 백엔드. */
export const run = (projectId: string, formats: OutputFormat[], dpi: number, jpgQuality: number): Promise<ExportDone | null> =>
  call<ExportDone | null>("export_run", { projectId, formats, dpi, jpgQuality });

/** 인쇄 그림(백엔드 `PrintImage`). 화면 주소는 `assetUrl("tmp", key)`, 크기는 프리셋 DPI 기준 실제 mm. */
export type PrintImage = { key: string; widthMm: number; heightMm: number };

/** 저장된 시안을 출력과 같은 그림으로 tmp 에 쓴다(F9 인쇄). 없는 id 는 null. */
export const printImage = (projectId: string): Promise<PrintImage | null> => call<PrintImage | null>("export_print_image", { projectId });
