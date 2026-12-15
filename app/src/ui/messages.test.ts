import { afterEach, describe, expect, it, vi } from "vitest";
import catalog from "../../shared/messages.ko.json";
import { format, formatError } from "./messages";

afterEach(() => {
  vi.restoreAllMocks();
});

describe("format", () => {
  it("자리표시를 params 로 바꾼다", () => {
    expect(format("E_RANGE", { field: "너비", min: 1, max: 4096 })).toBe("너비은(는) 1~4096 사이여야 합니다");
  });

  it("자리표시 없는 문구는 그대로", () => {
    expect(format("E_UPDATE_VERIFY")).toBe("업데이트 파일을 확인할 수 없어 설치하지 않았습니다");
  });

  it("값 안의 {…} 는 다시 바꾸지 않는다", () => {
    expect(format("E_CLI", { provider: "{detail}", detail: "x" })).toBe("{detail} 오류: x");
  });

  it("params 에 없는 이름은 자리표시를 그대로 둔다", () => {
    expect(format("I_UPDATE_AVAILABLE")).toBe("새 버전 {version} —");
  });

  it("없는 키면 코드 그대로 돌려주고 개발 콘솔에 경고한다", () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    expect(format("E_NOPE")).toBe("E_NOPE");
    expect(warn).toHaveBeenCalledOnce();
  });

  it("프로토타입 키(toString 등)는 없는 키로 본다", () => {
    vi.spyOn(console, "warn").mockImplementation(() => {});
    expect(format("toString")).toBe("toString");
    expect(format("__proto__")).toBe("__proto__");
  });
});

describe("format — 키 param 해석(F14)", () => {
  it("정해 둔 param 의 L_ 키 값은 그 문구로 바꾼다", () => {
    expect(format("E_CLI", { provider: "L_CONN_CLAUDE", detail: "x" })).toBe("Claude 오류: x");
    expect(format("E_FORMAT", { field: "L_FIELD_ATTACH", example: "L_PROJECT_NAME_HINT", max: 40 })).toBe(
      "첨부 파일 형식이 올바르지 않습니다 (1~40자)",
    );
  });

  it("바꾼 문구의 {x} 는 원래 params 로 한 번만 채운다", () => {
    expect(format("E_CLI", { provider: "L_CONN_CHIP", name: "{detail}", detail: "L_CONN_CLAUDE" })).toBe(
      "{detail} · L_CONN_CLAUDE 오류: Claude",
    );
  });

  it("L_ 키가 아니거나 정해 둔 param 이 아니면 그대로", () => {
    expect(format("E_CLI", { provider: "E_CLI", detail: "L_NOPE" })).toBe("E_CLI 오류: L_NOPE");
    expect(format("E_IMAGE_PIXELS", { file: "L_CONN_CLAUDE", limit: "4천만" })).toBe(
      "L_CONN_CLAUDE: 이미지가 너무 큽니다(최대 4천만 픽셀)",
    );
  });

  it("E_IMAGE_PIXELS 의 숫자 limit 는 만 단위로", () => {
    const want = "a.png: 이미지가 너무 큽니다(최대 4천만 픽셀)";
    expect(format("E_IMAGE_PIXELS", { file: "a.png", limit: 40_000_000 })).toBe(want);
    expect(format("E_IMAGE_PIXELS", { file: "a.png", limit: "40000000" })).toBe(want);
    expect(format("E_FILE_SIZE", { file: "a.png", limit: 10_000 })).toBe("a.png: 10000MB 를 넘습니다");
  });
});

describe("formatError", () => {
  it("`코드: 문구` 형태로 만든다", () => {
    expect(formatError({ code: "E_DATA_DIR", params: { path: "C:\\data" } })).toBe("E_DATA_DIR: C:\\data를 만들 수 없습니다");
    expect(formatError({ code: "E_UPDATE_DOWNLOAD" })).toBe("E_UPDATE_DOWNLOAD: 업데이트를 내려받지 못했습니다");
  });
});

describe("카탈로그", () => {
  it.each(Object.entries(catalog))("%s 의 자리표시는 모두 {영문} 형식이다", (_code, text) => {
    expect(text.replace(/\{[A-Za-z_]\w*\}/g, "")).not.toMatch(/[{}]/);
  });
});
