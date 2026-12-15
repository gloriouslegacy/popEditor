// T15.4(검색·복제 이름) · T15.13 의 화면 사전 검사 쪽(백엔드 rules·commands_input 과 같은 코드·params).
import { describe, expect, it } from "vitest";
import { limits } from "../../../domain";
import type { skills } from "../../../ipc";
import { setLanguage } from "../../../ui/messages";
import { checkSkill, copyName, filterSkills, shownTitle } from "./skillRules";

const BUILTIN = ["copy-polish", "sale-copy", "event-notice", "english-polish"];
const input = (over: Partial<skills.SkillInput> = {}): skills.SkillInput => ({
  name: "brand-tone",
  title: "Brand tone",
  description: "",
  body: "x",
  when: "manual",
  where: ["generate"],
  overwrite: false,
  ...over,
});
const check = (over: Partial<skills.SkillInput>) => {
  const err = checkSkill(input(over), BUILTIN);
  return err && { code: err.code, params: err.params };
};
const format = (field: string, example: string) => ({ code: "E_FORMAT", params: { field, example } });
const range = (field: string, min: number, max: number) => ({
  code: "E_RANGE",
  params: { field, min: String(min), max: String(max) },
});
const NAME_BAD = format("name", "L_SKILL_NAME_EXAMPLE");
const TITLE_MAX = limits.skillTitleMaxChars;
const DESC_MAX = limits.skillDescriptionMaxChars;

describe("checkSkill — 이름", () => {
  it("규칙에 맞는 값은 null", () => {
    expect(checkSkill(input(), BUILTIN)).toBeNull();
    expect(check({ name: "a".repeat(limits.skillNameMaxChars) })).toBeNull();
    expect(check({ name: "a1-b2-c3" })).toBeNull();
  });

  it.each(["", "-a", "a-", "a--b", "Brand", "brand_tone", "한글", "a b"])("형식 밖 %j → E_FORMAT name", (name) => {
    expect(check({ name })).toEqual(NAME_BAD);
  });

  it("상한 + 1 자 → E_FORMAT name", () => {
    expect(check({ name: "a".repeat(limits.skillNameMaxChars + 1) })).toEqual(NAME_BAD);
  });

  it("이름 길이는 UTF-8 바이트로 재서 제목 바이트 상한보다 먼저 거부", () => {
    const name = "가".repeat(Math.floor(limits.skillNameMaxChars / 3) + 1);
    expect(name.length).toBeLessThanOrEqual(limits.skillNameMaxChars);
    expect(check({ name, title: "a".repeat(TITLE_MAX * 4 + 1) })).toEqual(NAME_BAD);
  });

  it.each(["con", "nul", "aux", "prn", "com1", "com9", "lpt1", "lpt9"])("장치 이름 %s → RESERVED", (name) => {
    expect(check({ name })).toEqual(format("name", "L_SKILL_NAME_RESERVED"));
  });

  it.each(["com0", "lpt10", "con1", "console"])("장치 이름 밖 %s 는 통과", (name) => {
    expect(check({ name })).toBeNull();
  });

  it("기본 스킬 이름 → E_DUP_NAME(params 없음), 목록을 못 받았으면 백엔드에 맡김", () => {
    expect(check({ name: "sale-copy" })).toEqual({ code: "E_DUP_NAME", params: {} });
    expect(checkSkill(input({ name: "sale-copy" }), [])).toBeNull();
  });
});

describe("checkSkill — 제목·설명·본문·쓰는 곳", () => {
  it("제목 1~상한 자(앞뒤 공백 뺀 글자 수), 넘거나 비면 E_RANGE", () => {
    expect(check({ title: "가".repeat(TITLE_MAX) })).toBeNull();
    expect(check({ title: `  ${"a".repeat(TITLE_MAX)}  ` })).toBeNull();
    expect(check({ title: "가".repeat(TITLE_MAX + 1) })).toEqual(range("title", 1, TITLE_MAX));
    expect(check({ title: "   " })).toEqual(range("title", 1, TITLE_MAX));
    expect(check({ title: "" })).toEqual(range("title", 1, TITLE_MAX));
  });

  it("글자 수는 코드 포인트로 센다(이모지 하나 = 1)", () => {
    expect(check({ title: "\u{1F600}".repeat(TITLE_MAX) })).toBeNull();
  });

  it("U+FEFF 만 있는 제목은 백엔드처럼 1자로 본다", () => {
    expect(check({ title: String.fromCodePoint(0xfeff) })).toBeNull();
  });

  it("설명 0~상한 자", () => {
    expect(check({ description: "a".repeat(DESC_MAX) })).toBeNull();
    expect(check({ description: "a".repeat(DESC_MAX + 1) })).toEqual(range("description", 0, DESC_MAX));
  });

  const direction = [0x200e, 0x200f, 0x202a, 0x202e, 0x2066, 0x2069].map((c) => String.fromCodePoint(c));
  it.each(["\n", "\u0000", "\u007f", "\u0085", ...direction])(
    "제어·방향 문자 %j → E_FORMAT(제목·설명)",
    (c) => {
      expect(check({ title: `a${c}b` })).toEqual(format("title", "L_SKILL_TEXT_EXAMPLE"));
      expect(check({ description: `a${c}b` })).toEqual(format("description", "L_SKILL_TEXT_EXAMPLE"));
    },
  );

  it("본문은 UTF-8 바이트 1~상한", () => {
    const max = limits.skillBodyMaxBytes;
    expect(check({ body: "a".repeat(max) })).toBeNull();
    expect(check({ body: "" })).toEqual(range("body", 1, max));
    expect(check({ body: "a".repeat(max + 1) })).toEqual(range("body", 1, max));
    expect(check({ body: "가".repeat(Math.floor(max / 3) + 1) })).toEqual(range("body", 1, max));
  });

  it("쓰는 곳 1~2개, 같은 값 두 번은 E_FORMAT", () => {
    expect(check({ where: ["generate", "edit"] })).toBeNull();
    expect(check({ where: [] })).toEqual(range("where", 1, 2));
    expect(check({ where: ["edit", "edit"] })).toEqual(format("where", "generate"));
  });
});

describe("checkSkill — 칸 순서(백엔드와 같은 첫 오류)", () => {
  it("바이트 상한이 이름 형식보다 먼저, 이름 → 제목 → 설명 → 본문", () => {
    expect(check({ name: "Bad", title: "a".repeat(TITLE_MAX * 4 + 1) })).toEqual(range("title", 1, TITLE_MAX));
    expect(check({ name: "sale-copy", title: "" })).toEqual({ code: "E_DUP_NAME", params: {} });
    expect(check({ name: "Bad", title: "" })).toEqual(NAME_BAD);
    expect(check({ title: "", description: "\n" })).toEqual(range("title", 1, TITLE_MAX));
    expect(check({ description: "\n", body: "" })).toEqual(format("description", "L_SKILL_TEXT_EXAMPLE"));
  });

  it("params 에 사용자 값을 싣지 않는다", () => {
    const err = checkSkill(input({ name: "Secret-Name" }), BUILTIN);
    expect(JSON.stringify(err?.params)).not.toContain("Secret");
    expect(err?.message).toBe("skills_save E_FORMAT");
  });
});

const row = (name: string, over: Partial<skills.SkillRow> = {}): skills.SkillRow => ({
  name,
  title: name,
  description: "",
  when: "manual",
  where: ["generate", "edit"],
  enabled: true,
  builtin: false,
  bodyBytes: 1,
  ...over,
});
const SALE = row("sale-copy", {
  builtin: true,
  titleKey: "L_SKILL_BUILTIN_SALE_COPY_TITLE",
  descriptionKey: "L_SKILL_BUILTIN_SALE_COPY_DESC",
});
const ROWS = [SALE, row("brand-tone", { title: "Brand Tone", description: "Keep the VOICE steady" })];

describe("filterSkills (T15.4 검색)", () => {
  it("빈 글·공백이면 전부", () => {
    expect(filterSkills(ROWS, "  ")).toEqual(ROWS);
  });

  it("제목·이름·설명에서 대소문자 무시로 찾는다", () => {
    expect(filterSkills(ROWS, "brand tone").map((r) => r.name)).toEqual(["brand-tone"]);
    expect(filterSkills(ROWS, "BRAND-T").map((r) => r.name)).toEqual(["brand-tone"]);
    expect(filterSkills(ROWS, " voice ").map((r) => r.name)).toEqual(["brand-tone"]);
    expect(filterSkills(ROWS, "nothing")).toEqual([]);
  });

  it("기본 스킬은 화면 언어의 제목·설명으로 찾는다", () => {
    setLanguage("en");
    try {
      expect(shownTitle(SALE)).not.toBe(SALE.title);
      expect(filterSkills(ROWS, shownTitle(SALE).toUpperCase()).map((r) => r.name)).toEqual(["sale-copy"]);
    } finally {
      setLanguage("ko");
    }
    expect(filterSkills(ROWS, shownTitle(SALE)).map((r) => r.name)).toEqual(["sale-copy"]);
  });
});

describe("copyName (T15.4 복제 이름)", () => {
  it("<이름>-copy, 겹치면 -copy-2·-copy-3", () => {
    expect(copyName("brand-tone", ["brand-tone"])).toBe("brand-tone-copy");
    expect(copyName("brand-tone", ["brand-tone", "brand-tone-copy"])).toBe("brand-tone-copy-2");
    expect(copyName("brand-tone", ["brand-tone-copy", "Brand-Tone-Copy-2"])).toBe("brand-tone-copy-3");
  });

  it("기본 스킬도 같은 규칙", () => {
    expect(copyName("sale-copy", BUILTIN)).toBe("sale-copy-copy");
  });

  it("상한을 넘으면 원래 이름 뒤를 잘라 상한 안, 잘린 끝 - 는 뺌, 결과는 이름 규칙을 지킨다", () => {
    const max = limits.skillNameMaxChars;
    const long = "a".repeat(max);
    expect(copyName(long, [long])).toBe(`${"a".repeat(max - 5)}-copy`);
    const dashed = `${"a".repeat(max - 6)}-bcdef`;
    const copy = copyName(dashed, []);
    expect(copy).toBe(`${"a".repeat(max - 6)}-copy`);
    const second = copyName(long, [`${"a".repeat(max - 5)}-copy`]);
    expect(second).toBe(`${"a".repeat(max - 7)}-copy-2`);
    for (const name of [copy, second]) expect(checkSkill(input({ name }), BUILTIN)).toBeNull();
  });
});
