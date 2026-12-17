import { limits, type Grid, type OutputFormat } from "../../domain";
import type { ExportPrep } from "../../ipc";
import type { MessageParams } from "../../ui/messages";

/** 출력 화면이 들고 있는 값(F9). 숫자 칸은 입력 중 글자 그대로, 검사 때 숫자로. */
export type ExportDraft = { formats: OutputFormat[]; dpi: string; jpgQuality: string };

export type NumField = "dpi" | "jpgQuality";

/** 칸 옆에 보일 오류(`ui/messages` formatError 로 그림). */
export type FieldError = { code: "E_REQUIRED" | "E_RANGE"; params: MessageParams };

/** 화면 순서 고정. 라벨은 형식 이름, 설명은 한 줄. */
export const FORMATS: [OutputFormat, string, string][] = [
  ["png", "L_OUT_PNG", "I_EXPORT_FMT_PNG"],
  ["jpg", "L_OUT_JPG", "I_EXPORT_FMT_JPG"],
  ["pdf", "L_OUT_PDF", "I_EXPORT_FMT_PDF"],
  ["ai", "L_OUT_AI", "I_EXPORT_FMT_AI"],
];

const RANGES: Record<NumField, [label: string, min: number, max: number]> = {
  dpi: ["L_FIELD_DPI", limits.dpiMin, limits.dpiMax],
  jpgQuality: ["L_FIELD_JPG_QUALITY", limits.jpgQualityMin, limits.jpgQualityMax],
};

/** 1인치 = 25.4mm 를 정수로 비교하려고 10배 한 값(core validate.rs 와 같음). */
const MM_PER_INCH_X10 = 254;

/** 첫 값 = 프리셋 기본값(ExportPrep, 이번 출력만 바꿈). */
export const draftOf = ({ formats, dpi, jpgQuality }: Pick<ExportPrep, "formats" | "dpi" | "jpgQuality">): ExportDraft => ({
  formats,
  dpi: String(dpi),
  jpgQuality: String(jpgQuality),
});

/** 즉시 범위 검사(백엔드가 최종). 정수만, 빈 칸은 E_REQUIRED. */
export function fieldError(field: NumField, raw: string): FieldError | null {
  const [label, min, max] = RANGES[field];
  const s = raw.trim();
  if (s === "") return { code: "E_REQUIRED", params: { field: label } };
  const n = /^\d+$/.test(s) ? Number(s) : NaN;
  return n >= min && n <= max ? null : { code: "E_RANGE", params: { field: label, min, max } };
}

/**
 * PDF·.ai 페이지 긴 변이 상한(limits `pdfPageMaxMm`)을 넘으면 상한 안에 드는 최소 DPI, 아니면 null.
 * core `preset_warnings` 와 같은 정수 식: 긴 변 × 254 > 상한 × 10 × DPI 이면 막고 최소 = ⌈긴 변 × 254 ÷ (상한 × 10)⌉.
 */
export function pdfMinDpi(w: number, h: number, dpi: number): number | null {
  const side = Math.max(w, h) * MM_PER_INCH_X10;
  const max = limits.pdfPageMaxMm * 10;
  return side > max * dpi ? Math.ceil(side / max) : null;
}

/** px 크기를 DPI 기준 mm 로, 정수로 반올림(.5 는 올림). 25.4 를 정수 254 로 곱해 부동소수 오차를 피한다. */
export const mmSize = (w: number, h: number, dpi: number) => {
  const mm = (px: number) => Math.round((px * MM_PER_INCH_X10) / (dpi * 10));
  return { w: mm(w), h: mm(h) };
};

/** 비디오월 한 칸 px. 백엔드 exporter `region` 처럼 나머지는 마지막 열·행에 붙으므로 앞 칸 크기를 보인다. */
export const tileSize = (w: number, h: number, { cols, rows }: Grid) => ({ w: Math.floor(w / cols), h: Math.floor(h / rows) });

/** 페이지 크기 상한이 걸리는 형식. */
export const isVector = (f: OutputFormat) => f === "pdf" || f === "ai";

/** 실제로 내보낼 형식: 페이지가 너무 크면(minDpi ≠ null) PDF·.ai 만 뺀다. */
export const activeFormats = (formats: OutputFormat[], minDpi: number | null): OutputFormat[] =>
  minDpi === null ? formats : formats.filter((f) => !isVector(f));

/** 고른 형식 순서는 FORMATS 순으로 고정. */
export const toggleFormat = (formats: OutputFormat[], target: OutputFormat): OutputFormat[] =>
  FORMATS.map(([f]) => f).filter((f) => (f === target ? !formats.includes(f) : formats.includes(f)));
