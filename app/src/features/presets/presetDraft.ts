import { limits as L, type LogoAnchor, type OutputFormat, type Preset, type RequiredTextPlacement } from "../../domain";
import type { presets } from "../../ipc";
import { format, formatError, type MessageParams } from "../../ui/messages";

/** 칸 JSON 경로(백엔드 params.field) → 라벨 키. 매핑은 이 한 곳에서(brand.* 는 E9c 용). */
const FIELD_LABELS: Record<string, string> = {
  name: "L_FIELD_NAME",
  w: "L_FIELD_W",
  h: "L_FIELD_H",
  "grid.cols": "L_FIELD_GRID_COLS",
  "grid.rows": "L_FIELD_GRID_ROWS",
  outputs: "L_FIELD_OUTPUTS",
  dpi: "L_FIELD_DPI",
  fileNamePattern: "L_FIELD_FILE_NAME_PATTERN",
  "safeMargin.top": "L_FIELD_SAFE_TOP",
  "safeMargin.bottom": "L_FIELD_SAFE_BOTTOM",
  "safeMargin.left": "L_FIELD_SAFE_LEFT",
  "safeMargin.right": "L_FIELD_SAFE_RIGHT",
  logoAnchor: "L_FIELD_LOGO_ANCHOR",
  "brand.logos": "L_FIELD_BRAND_LOGOS",
  "brand.colors": "L_FIELD_BRAND_COLORS",
  "brand.titleFont": "L_FIELD_BRAND_TITLE_FONT",
  "brand.bodyFont": "L_FIELD_BRAND_BODY_FONT",
  "brand.requiredTexts": "L_FIELD_BRAND_REQUIRED_TEXTS",
  "brand.requiredTextPlacement": "L_FIELD_BRAND_REQUIRED_TEXT_PLACEMENT",
};

/** 라벨 키가 없는 경로는 경로 그대로. */
export const fieldLabel = (path: string): string => (Object.hasOwn(FIELD_LABELS, path) ? format(FIELD_LABELS[path]) : path);

/** 오류·경고 문구: params.field 를 한글 라벨로 바꾸고, hint param 이 있으면 그 키 문구를 덧붙인다. */
export function errorText(e: { code: string; params?: MessageParams }): string {
  const params = { ...e.params };
  if (typeof params.field === "string") params.field = fieldLabel(params.field);
  const text = formatError({ code: e.code, params });
  return typeof params.hint === "string" ? `${text} ${format(params.hint)}` : text;
}

/** 폼이 문자열로 들고 있는 칸(입력 중 값). 숫자 칸은 저장·검사 때 숫자로 바꾼다. */
export type TextField =
  | "name"
  | "w"
  | "h"
  | "grid.cols"
  | "grid.rows"
  | "dpi"
  | "fileNamePattern"
  | "safeMargin.top"
  | "safeMargin.bottom"
  | "safeMargin.left"
  | "safeMargin.right";

/** 편집 중 상태: 문자열 칸은 text, 나머지(출력 형식·로고 위치·브랜드 등)는 preset. */
export type Draft = { preset: Preset; text: Record<TextField, string> };

/** 칸 경로 → 문구(이미 errorText 를 거친 값). */
export type Errors = Partial<Record<string, string>>;

/** 폼에 칸이 있는 경로. 이 밖의 백엔드 오류는 폼 아래 목록으로 보인다. */
export const FORM_FIELDS = new Set(Object.keys(FIELD_LABELS).filter((f) => !f.startsWith("brand.")));

/** 새 프리셋 기본값(명세 F3). */
export const newPreset = (): Preset => ({
  v: 1,
  id: "",
  name: "",
  w: 1080,
  h: 1920,
  grid: { cols: 1, rows: 1 },
  outputs: ["png"],
  dpi: 72,
  colorSpace: "srgb",
  fileNamePattern: "{project}_{preset}_{n}",
  brand: {
    logos: [],
    colors: [],
    titleFont: { family: "Pretendard", weight: 700 },
    bodyFont: { family: "Pretendard", weight: 400 },
    requiredTexts: [],
    requiredTextPlacement: "bottomMargin",
  },
  safeMargin: { top: 0, bottom: 0, left: 0, right: 0 },
  logoAnchor: "none",
});

export function toDraft(p: Preset): Draft {
  const m = p.safeMargin;
  const values: Record<TextField, string | number> = {
    name: p.name,
    w: p.w,
    h: p.h,
    "grid.cols": p.grid.cols,
    "grid.rows": p.grid.rows,
    dpi: p.dpi,
    fileNamePattern: p.fileNamePattern,
    "safeMargin.top": m.top,
    "safeMargin.bottom": m.bottom,
    "safeMargin.left": m.left,
    "safeMargin.right": m.right,
  };
  const text = Object.fromEntries(Object.entries(values).map(([k, v]) => [k, String(v)]));
  return { preset: p, text: text as Record<TextField, string> };
}

export function toPreset({ preset, text }: Draft): Preset {
  const n = (k: TextField) => Number(text[k]);
  return {
    ...preset,
    name: text.name,
    w: n("w"),
    h: n("h"),
    grid: { cols: n("grid.cols"), rows: n("grid.rows") },
    dpi: n("dpi"),
    fileNamePattern: text.fileNamePattern,
    safeMargin: { top: n("safeMargin.top"), bottom: n("safeMargin.bottom"), left: n("safeMargin.left"), right: n("safeMargin.right") },
  };
}

/** 빈 칸 null, 0 이상 정수가 아니면 NaN. */
const intOf = (s: string): number | null => (s.trim() === "" ? null : /^\d+$/.test(s.trim()) ? Number(s) : NaN);

/** 미리보기 props(F3): 0 이상 정수가 아닌 칸은 NaN 으로 넘긴다(범위 밖과 함께 Preview 가 빈 상자로 그림). */
export function previewOf({ preset, text }: Draft) {
  const n = (k: TextField) => intOf(text[k]) ?? NaN;
  const safe = { top: n("safeMargin.top"), bottom: n("safeMargin.bottom"), left: n("safeMargin.left"), right: n("safeMargin.right") };
  return { w: n("w"), h: n("h"), cols: n("grid.cols"), rows: n("grid.rows"), safe, anchor: preset.logoAnchor };
}

const rangeCode = (v: number | null, min: number, max: number): string | null =>
  v === null ? "E_REQUIRED" : Number.isInteger(v) && v >= min && v <= max ? null : "E_RANGE";

const CHAR_RANGES: [TextField, number, number][] = [
  ["name", L.presetNameMinChars, L.presetNameMaxChars],
  ["fileNamePattern", L.fileNamePatternMinChars, L.fileNamePatternMaxChars],
];
const NUM_RANGES: [TextField, number, number][] = [
  ["w", L.presetSizeMinPx, L.presetSizeMaxPx],
  ["h", L.presetSizeMinPx, L.presetSizeMaxPx],
  ["grid.cols", L.gridMin, L.gridMax],
  ["grid.rows", L.gridMin, L.gridMax],
  ["dpi", L.dpiMin, L.dpiMax],
];
const MARGIN_SIDES: [TextField, TextField][] = [
  ["safeMargin.top", "h"],
  ["safeMargin.bottom", "h"],
  ["safeMargin.left", "w"],
  ["safeMargin.right", "w"],
];

/** 즉시 검사(domain limits 범위만, 그 밖은 presets.validate). 이름은 앞뒤 공백을 빼고 센다. */
export function checkDraft({ preset, text }: Draft): Errors {
  const out: Errors = {};
  const put = (field: string, code: string | null, min = 0, max = 0, key = field) => {
    const params: MessageParams = code === "E_RANGE" ? { field, min, max } : { field };
    if (code) out[key] = errorText({ code, params });
  };
  for (const [f, min, max] of CHAR_RANGES) {
    const n = [...(f === "name" ? text[f].trim() : text[f])].length;
    put(f, rangeCode(n || null, min, max), min, max);
  }
  for (const [f, min, max] of NUM_RANGES) put(f, rangeCode(intOf(text[f]), min, max), min, max);
  for (const [f, side] of MARGIN_SIDES) {
    if (out[side]) continue; // 변 길이가 틀리면 여백 상한을 셀 수 없다.
    const max = Math.floor((Number(text[side]) * L.safeMarginMaxPercentOfSide) / 100);
    put(f, rangeCode(intOf(text[f]), 0, max), 0, max);
  }
  put("outputs", preset.outputs.length < L.outputsMin ? "E_REQUIRED" : null);
  // 필수 문구는 줄마다 `brand.requiredTexts.<i>` 칸에(라벨은 brand.requiredTexts). 개수 상한은 추가 버튼이 막는다.
  const [tMin, tMax] = [L.requiredTextMinChars, L.requiredTextMaxChars];
  preset.brand.requiredTexts.forEach((t, i) =>
    put("brand.requiredTexts", rangeCode([...t].length || null, tMin, tMax), tMin, tMax, `brand.requiredTexts.${i}`),
  );
  return out;
}

/** 색 입력 칸 즉시 검사(`#RRGGBB`, 소문자 허용 — 저장 때 백엔드가 대문자로). 빈 칸은 오류가 아니라 추가만 막는다. */
export const hexError = (s: string): string | null =>
  s === "" || /^#[0-9a-fA-F]{6}$/.test(s) ? null : errorText({ code: "E_FORMAT", params: { field: "brand.colors", example: "#RRGGBB" } });

/** presets.validate·save 결과의 화면용 모양. */
export type Check = { errors: Errors; warnings: string[]; example: string | null };

export const fromValidate = (r: presets.ValidateResult): Check => ({
  errors: Object.fromEntries(r.errors.map((e) => [e.params.field ?? "", errorText(e)])),
  warnings: r.warnings.map(errorText),
  example: r.fileNameExample,
});

/** 방향 라벨 키(w·h 로 계산, 표시만). 숫자가 아니면 null. */
export function orientKey(w: string, h: string): string | null {
  const a = intOf(w);
  const b = intOf(h);
  if (!a || !b) return null;
  return a > b ? "L_ORIENT_LANDSCAPE" : a < b ? "L_ORIENT_PORTRAIT" : "L_ORIENT_SQUARE";
}

/** 해상도 칩(#resChips) 너비×높이. */
export const SIZE_CHIPS: [number, number][] = [
  [1080, 1920],
  [1920, 1080],
  [3840, 2160],
  [2160, 3840],
  [1080, 1080],
];

export const OUTPUT_FORMATS: [OutputFormat, string][] = [
  ["png", "L_OUT_PNG"],
  ["jpg", "L_OUT_JPG"],
  ["pdf", "L_OUT_PDF"],
  ["ai", "L_OUT_AI"],
];

export const LOGO_ANCHORS: [LogoAnchor, string][] = [
  ["none", "L_ANCHOR_NONE"],
  ["tl", "L_ANCHOR_TL"],
  ["tr", "L_ANCHOR_TR"],
  ["bl", "L_ANCHOR_BL"],
  ["br", "L_ANCHOR_BR"],
  ["bc", "L_ANCHOR_BC"],
];

export const TEXT_PLACEMENTS: [RequiredTextPlacement, string][] = [
  ["bottomMargin", "L_PLACE_BOTTOM_MARGIN"],
  ["besideLogo", "L_PLACE_BESIDE_LOGO"],
];
