import { describe, expect, it } from "vitest";
import { checkDraft, errorText, fieldLabel, fromValidate, newPreset, orientKey, toDraft, toPreset, type TextField } from "./presetDraft";

/** 기본값에서 한 칸만 바꾼 Draft 의 즉시 검사 결과. */
const checkWith = (text: Partial<Record<TextField, string>>) => {
  const d = toDraft({ ...newPreset(), name: "본관 1F 세로" });
  return checkDraft({ ...d, text: { ...d.text, ...text } });
};

describe("newPreset", () => {
  it("명세 F3 기본값 그대로다", () => {
    expect(newPreset()).toEqual({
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
  });

  it("toDraft → toPreset 왕복이 같은 값이다(문자열 칸은 저장 때 숫자로)", () => {
    const p = { ...newPreset(), name: "a", safeMargin: { top: 1, bottom: 2, left: 3, right: 4 } };
    expect(toDraft(p).text.w).toBe("1080");
    expect(toPreset(toDraft(p))).toEqual(p);
  });
});

describe("checkDraft 경계값", () => {
  it.each([
    ["w", "15", "E_RANGE: 너비은(는) 16~16384 사이여야 합니다"],
    ["w", "16", undefined],
    ["h", "16384", undefined],
    ["h", "16385", "E_RANGE: 높이은(는) 16~16384 사이여야 합니다"],
    ["grid.cols", "0", "E_RANGE: 분할 열은(는) 1~8 사이여야 합니다"],
    ["grid.cols", "1", undefined],
    ["grid.rows", "8", undefined],
    ["grid.rows", "9", "E_RANGE: 분할 행은(는) 1~8 사이여야 합니다"],
    ["dpi", "71", "E_RANGE: DPI은(는) 72~600 사이여야 합니다"],
    ["dpi", "72", undefined],
    ["dpi", "600", undefined],
    ["dpi", "601", "E_RANGE: DPI은(는) 72~600 사이여야 합니다"],
    ["dpi", "7.5", "E_RANGE: DPI은(는) 72~600 사이여야 합니다"],
    ["w", "", "E_REQUIRED: 너비을(를) 입력하세요"],
  ] as const)("%s=%s → %s", (field, value, expected) => {
    expect(checkWith({ [field]: value })[field]).toBe(expected);
  });

  it("이름은 앞뒤 공백을 빼고 1~40자, 파일명 규칙은 1~100자", () => {
    expect(checkWith({ name: "   " }).name).toBe("E_REQUIRED: 이름을(를) 입력하세요");
    expect(checkWith({ name: "가".repeat(40) }).name).toBeUndefined();
    expect(checkWith({ name: "가".repeat(41) }).name).toBe("E_RANGE: 이름은(는) 1~40 사이여야 합니다");
    expect(checkWith({ fileNamePattern: "a".repeat(101) }).fileNamePattern).toBe("E_RANGE: 파일명 규칙은(는) 1~100 사이여야 합니다");
  });

  it("안전 여백은 0~변 길이의 절반, 변 길이가 틀리면 여백은 검사하지 않는다", () => {
    expect(checkWith({ "safeMargin.top": "960" })["safeMargin.top"]).toBeUndefined();
    expect(checkWith({ "safeMargin.top": "961" })["safeMargin.top"]).toBe("E_RANGE: 안전 여백 위은(는) 0~960 사이여야 합니다");
    expect(checkWith({ "safeMargin.left": "541" })["safeMargin.left"]).toBe("E_RANGE: 안전 여백 왼쪽은(는) 0~540 사이여야 합니다");
    expect(checkWith({ w: "x", "safeMargin.left": "9999" })["safeMargin.left"]).toBeUndefined();
  });

  it("출력 형식이 없으면 E_REQUIRED", () => {
    const d = toDraft({ ...newPreset(), name: "a", outputs: [] });
    expect(checkDraft(d)).toEqual({ outputs: "E_REQUIRED: 출력 형식을(를) 입력하세요" });
  });
});

describe("문구", () => {
  it("field 경로를 한글 라벨로, 모르는 경로는 그대로", () => {
    expect(fieldLabel("grid.cols")).toBe("분할 열");
    expect(fieldLabel("brand.requiredTexts")).toBe("필수 문구");
    expect(fieldLabel("id")).toBe("id");
  });

  it("hint param 이 있으면 그 키 문구를 덧붙인다", () => {
    expect(errorText({ code: "E_FILE_BROKEN", params: { file: "a.svg", hint: "I_SVG_RESAVE" } })).toBe(
      "E_FILE_BROKEN: a.svg: 파일을 읽을 수 없습니다 SVG 1.1 표준(Illustrator '최소' 옵션 등)으로 다시 저장해 주세요",
    );
  });

  it("validate 결과를 칸별 문구·경고·예시로 바꾼다", () => {
    const r = fromValidate({
      errors: [{ code: "E_TOKEN", message: "", params: { field: "fileNamePattern", token: "{x}" } }],
      warnings: [{ code: "W_TILE_UNEVEN", params: {} }],
      fileNameExample: "봄세일_본관 1F 세로_1.png",
    });
    expect(r).toEqual({
      errors: { fileNamePattern: "E_TOKEN: {x}은(는) 쓸 수 없는 토큰입니다" },
      warnings: ["W_TILE_UNEVEN: 타일 크기가 고르지 않습니다(나머지 px 는 마지막 열·행에 더함)"],
      example: "봄세일_본관 1F 세로_1.png",
    });
  });

  it("방향은 w·h 로 계산하고 숫자가 아니면 null", () => {
    expect(orientKey("1920", "1080")).toBe("L_ORIENT_LANDSCAPE");
    expect(orientKey("1080", "1920")).toBe("L_ORIENT_PORTRAIT");
    expect(orientKey("1080", "1080")).toBe("L_ORIENT_SQUARE");
    expect(orientKey("", "1080")).toBeNull();
  });
});
