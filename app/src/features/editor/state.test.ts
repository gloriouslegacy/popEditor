import { describe, expect, it } from "vitest";
import { limits, type Design, type Element } from "../../domain";
import { editorReducer, initEditor, type EditorState } from "./editorState";
import { checkField, type InputField } from "./fieldRules";
import { fitHeight } from "./fitHeight";

const box = { x: 10, y: 20, w: 100, h: 50, rotation: 0 };
const text: Element = {
  id: "aaaaaaaa", ...box, kind: "text", text: "봄 세일", font: { family: "Pretendard", weight: 700 },
  size: 96, color: "#112233", align: "left", lineHeight: 1.2,
};
const image: Element = { id: "bbbbbbbb", ...box, kind: "image", src: null, fit: "cover", aiNote: "빨간 운동화" };
const path: Element = { id: "cccccccc", ...box, kind: "shape", fill: "#FF0000", stroke: null, geom: "path", d: "M0 0L10 10Z" };
const design: Design = { v: 1, canvas: { w: 1080, h: 1080, background: "#FFFFFF" }, elements: [text, image, path] };

const ok = (el: Element, field: InputField, raw: string) => {
  const r = checkField(el, field, raw);
  expect(r.ok).toBe(true);
  return r.value.value;
};
const rejected = (el: Element, field: InputField, raw: string, code = "E_RANGE") => {
  const r = checkField(el, field, raw);
  expect(r.ok).toBe(false);
  if (!r.ok) expect(r.error.code).toBe(code);
  return r.value.value;
};

describe("fieldRules 숫자 칸 (T8.2·T8.8)", () => {
  it.each(["w", "h"] as const)("%s 0·32769 거부(이전 값), 1·32768 통과", (f) => {
    expect(rejected(text, f, "0")).toBe(text[f]);
    expect(rejected(text, f, "32769")).toBe(text[f]);
    expect(ok(text, f, "1")).toBe(1);
    expect(ok(text, f, "32768")).toBe(32768);
  });

  it.each(["x", "y"] as const)("%s −16385·32769 거부, −16384·32768 통과", (f) => {
    expect(rejected(text, f, "-16385")).toBe(text[f]);
    expect(rejected(text, f, "32769")).toBe(text[f]);
    expect(ok(text, f, "-16384")).toBe(-16384);
    expect(ok(text, f, "32768")).toBe(32768);
  });

  it("글자 크기 0·2001 거부, 1·2000 통과", () => {
    expect(rejected(text, "size", "0")).toBe(96);
    expect(rejected(text, "size", "2001")).toBe(96);
    expect(ok(text, "size", "1")).toBe(1);
    expect(ok(text, "size", "2000")).toBe(2000);
  });

  it.each(["", "abc", "1.5", "1e3", "12px", " "])("숫자 아님 %j → E_RANGE·이전 값", (raw) => {
    expect(rejected(text, "w", raw)).toBe(100);
    expect(checkField(text, "w", raw)).toMatchObject({ error: { params: { field: "w", min: 1, max: limits.elementSizeMaxPx } } });
  });

  it("앞뒤 공백은 지우고 읽는다", () => {
    expect(ok(text, "x", " 42 ")).toBe(42);
  });
});

describe("fieldRules 글자·색 칸 (T8.6·T8.8)", () => {
  it("텍스트 500자 통과·501자 E_RANGE·이전 값(코드 포인트)", () => {
    expect(ok(text, "text", "가".repeat(500))).toBe("가".repeat(500));
    expect(ok(text, "text", "😀".repeat(500))).toBe("😀".repeat(500));
    expect(rejected(text, "text", "a".repeat(501))).toBe("봄 세일");
  });

  it("HEX 오류 → E_FORMAT·이전 값, 소문자 허용", () => {
    for (const raw of ["#12345", "112233", "#GGGGGG", "", "#1122334"]) expect(rejected(text, "color", raw, "E_FORMAT")).toBe("#112233");
    expect(ok(text, "color", "#aabbcc")).toBe("#aabbcc");
  });

  it("도형 색 빈 칸 = 채움 없음(null)", () => {
    expect(ok(path, "color", "")).toBeNull();
    expect(rejected(path, "color", "red", "E_FORMAT")).toBe("#FF0000");
  });

  it("aiNote 300 통과·301 E_RANGE·이전 값(한글·이모지 코드 포인트)", () => {
    expect(ok(image, "aiNote", "가".repeat(300))).toBe("가".repeat(300));
    expect(ok(image, "aiNote", "😀".repeat(300))).toBe("😀".repeat(300));
    expect(rejected(image, "aiNote", "가".repeat(301))).toBe("빨간 운동화");
    expect(rejected(image, "aiNote", "😀".repeat(301))).toBe("빨간 운동화");
  });

  it("aiNote 앞뒤 공백 제거, 공백만 → 필드 삭제", () => {
    expect(ok(image, "aiNote", "  흰 배경  ")).toBe("흰 배경");
    expect(ok(image, "aiNote", " \n\t ")).toBeUndefined();
    const s = editorReducer(initEditor(design), { type: "setProp", id: image.id, value: { field: "aiNote", value: undefined } });
    expect("aiNote" in s.design.elements[1]).toBe(false);
  });
});

describe("editorState", () => {
  const start = (): EditorState => initEditor(design);

  it("선택은 rev 를 바꾸지 않는다", () => {
    const s = editorReducer(start(), { type: "select", id: text.id });
    expect(s.selected).toBe(text.id);
    expect(s.rev).toBe(0);
  });

  it("속성 변경·이동마다 rev 증가, 같은 값·없는 id 는 그대로", () => {
    let s = editorReducer(start(), { type: "setProp", id: text.id, value: { field: "text", value: "봄맞이 세일" } });
    expect(s.rev).toBe(1);
    expect(s.design.elements[0]).toMatchObject({ text: "봄맞이 세일" });
    s = editorReducer(s, { type: "move", id: text.id, x: 33.6, y: -99999 });
    expect(s.rev).toBe(2);
    expect(s.design.elements[0]).toMatchObject({ x: 34, y: limits.elementPosMinPx });
    expect(editorReducer(s, { type: "move", id: text.id, x: 34, y: limits.elementPosMinPx })).toBe(s);
    expect(editorReducer(s, { type: "move", id: "ffffffff", x: 1, y: 1 })).toBe(s);
    expect(design.elements[0]).toBe(text);
  });

  it("글자 크기·폰트·색은 그 요소에 반영", () => {
    let s = editorReducer(start(), { type: "setProp", id: text.id, value: { field: "size", value: 120 } });
    s = editorReducer(s, { type: "setProp", id: text.id, value: { field: "font", value: { family: "Pretendard", weight: 400 } } });
    s = editorReducer(s, { type: "setProp", id: path.id, value: { field: "color", value: null } });
    expect(s.design.elements[0]).toMatchObject({ size: 120, font: { weight: 400 } });
    expect(s.design.elements[2]).toMatchObject({ fill: null });
    expect(s.rev).toBe(3);
  });

  it("path W·H 변경 때 d 불변 (T8.7)", () => {
    let s = editorReducer(start(), { type: "setProp", id: path.id, value: { field: "w", value: 300 } });
    s = editorReducer(s, { type: "setProp", id: path.id, value: { field: "h", value: 7 } });
    expect(s.design.elements[2]).toMatchObject({ w: 300, h: 7, geom: "path", d: "M0 0L10 10Z" });
  });
});

describe("fitHeight (T8.4)", () => {
  it("넘치면 ceil 로 늘림", () => expect(fitHeight(50, 80.2)).toBe(81));
  it("넘치지 않으면 줄이지 않음", () => {
    expect(fitHeight(50, 20)).toBe(50);
    expect(fitHeight(50, 50)).toBe(50);
  });
  it("상한 clamp", () => expect(fitHeight(50, limits.elementSizeMaxPx + 500)).toBe(limits.elementSizeMaxPx));
});
