import { describe, expect, it } from "vitest";
import basic from "../../shared/fixtures/design/v1/basic.json";
import { limits, type Design, type Element } from ".";

// Rust 가 읽는 키 — app/src-tauri/crates/core/src/validate.rs `struct Limits`·validate_design.rs `struct DesignLimits` 필드(serde camelCase)
// 와 앱 크레이트(jobs·assets·projects)가 키 이름으로 읽는 값. Rust 쪽을 바꾸면 여기도 함께 바꾼다.
const RUST_LIMIT_KEYS = [
  "presetNameMinChars",
  "presetNameMaxChars",
  "presetSizeMinPx",
  "presetSizeMaxPx",
  "gridMin",
  "gridMax",
  "outputsMin",
  "dpiMin",
  "dpiMax",
  "jpgQualityMin",
  "jpgQualityMax",
  "jpgQualityDefault",
  "printImageMaxPx",
  "exportImagesMaxPixels",
  "fileNamePatternMinChars",
  "fileNamePatternMaxChars",
  "fileNameMaxChars",
  "brandLogosMax",
  "brandColorsMax",
  "requiredTextsMax",
  "requiredTextMinChars",
  "requiredTextMaxChars",
  "safeMarginMaxPercentOfSide",
  "pdfPageMaxMm",
  "elementsMax",
  "elementPosMinPx",
  "elementPosMaxPx",
  "elementSizeMinPx",
  "elementSizeMaxPx",
  "elementRotationMinDeg",
  "elementRotationMaxDeg",
  "textSizeMinPx",
  "textSizeMaxPx",
  "textMaxChars",
  "lineHeightMin",
  "lineHeightMax",
  "pathDMaxChars",
  "promptMaxChars",
  "attachmentsMax",
  "designsMin",
  "designsMax",
  "attachmentImageMaxBytes",
  "attachmentPdfMaxBytes",
  "pdfPageMaxAreaPx",
  "pdfChildMemoryMaxBytes",
  "projectNameMaxChars",
  "editMessageMaxChars",
  "chatLinesMax",
  "chatReplyMaxChars",
  "imageNoteMaxChars",
  "editOpsMax",
  "designFileMaxBytes",
  "chatFileMaxBytes",
  "sseEventMaxBytes",
  "attachmentImageMaxPixels",
  "attachmentImageMaxEdgePx",
  "anthropicImageMaxBase64Bytes",
  "geminiRequestMaxBytes",
  "openaiRequestMaxBytes",
  "linkUrlMaxBytes",
  "cliLoginDeadlineSecs",
  "cliLogoutDeadlineSecs",
  "cliLoginOutputMaxBytes",
  "cliLoginCodeMaxChars",
  "cliLoginCodeMaxWrites",
  "clipboardReadTimeoutSecs",
  "usageCliDeadlineSecs",
  "usageHttpDeadlineSecs",
  "usageOutputMaxBytes",
  "usageModelNameMaxChars",
  "usageWindowsMax",
  "usageAutoFreshSecs",
  "usageForceGapSecs",
  "usageStaleMaxSecs",
  "usageStaleRefusedMaxSecs",
  "usageRetryMinSecs",
  "usageRetryMaxSecs",
  "usageRateLimitDefaultSecs",
  "usageRateLimitMaxSecs",
  "usageExitWaitSecs",
  "usageTokenFileMaxBytes",
  "usageTokenMaxChars",
  "usageAccountIdMaxChars",
  "usageAppServerDeadlineSecs",
  "modelListDeadlineSecs",
  "modelListMaxBytes",
  "modelListMaxItems",
  "openRouterModelListMaxBytes",
  "openRouterModelListMaxItems",
  "codexModelListMaxBytes",
  "modelsCacheMaxBytes",
  "authExchangeDeadlineSecs",
  "authExchangeMaxBytes",
  "skillBodyMaxBytes",
  "skillsRequestMaxBytes",
  "skillFrontmatterMaxBytes",
  "skillsMineMax",
  "skillNameMaxChars",
  "skillTitleMaxChars",
  "skillDescriptionMaxChars",
  "skillFolderScanMaxEntries",
  "skillZipMaxBytes",
  "skillZipMaxEntries",
  "skillPasteMaxBytes",
  "skillDownloadMaxBytes",
  "skillDownloadDeadlineSecs",
  "pcFontFilesMax",
  "ttcFacesMax",
  "pcFontDirDepthMax",
  "fontFileMaxBytes",
  "noticesMaxBytes",
];

const KINDS: ReadonlySet<Element["kind"]> = new Set(["text", "image", "shape"]);

describe("공유 fixture 와 생성 타입", () => {
  // JSON import 는 문자열 리터럴이 string 으로 넓어지므로 단언으로 받는다(필드 타입이 어긋나면 tsc 가 거부).
  const design = basic as Design;

  it("basic.json 은 Design 모양이고 세 kind 를 모두 담는다", () => {
    expect(design.v).toBe(1);
    expect(typeof design.canvas.w).toBe("number");
    for (const el of design.elements) expect(KINDS.has(el.kind)).toBe(true);
    expect(new Set(design.elements.map((el) => el.kind))).toEqual(KINDS);
  });

  it("숫자는 값으로 비교한다(Rust 0.0 = JS 0)", () => {
    expect(design.elements[0].rotation).toBe(0);
    expect(design.elements[3].rotation).toBe(12.5);
  });
});

describe("limits", () => {
  it("키 집합이 Rust Limits 필드와 같다", () => {
    expect(Object.keys(limits).sort()).toEqual([...RUST_LIMIT_KEYS].sort());
  });

  it("값은 모두 유한한 number 다", () => {
    for (const v of Object.values(limits)) expect(Number.isFinite(v)).toBe(true);
  });

  it("읽기 전용이다", () => {
    expect(Object.isFrozen(limits)).toBe(true);
  });
});
