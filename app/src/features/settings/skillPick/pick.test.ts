// T15.7(규칙: 합계 상한 초과 → 막음)·T15.8(규칙: 팝업 거르기) — 판정은 백엔드 select_tests 와 같은 고정값을 읽는다.
import { describe, expect, it } from "vitest";
import table from "../../../../shared/fixtures/skills/select.json";
import { limits } from "../../../domain";
import { AppError, type skills } from "../../../ipc";
import { formatError, setLanguage } from "../../../ui/messages";
import { candidates, selectSkills, skillsOver } from "./pick";

type Entry = { name: string; builtin: boolean; enabled: boolean; when: string; where: string[]; bodyBytes: number };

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
const fromEntry = (e: Entry): skills.SkillRow =>
  row(e.name, {
    builtin: e.builtin,
    enabled: e.enabled,
    when: e.when as skills.SkillWhen,
    where: e.where as skills.SkillWhere[],
    bodyBytes: e.bodyBytes,
  });
const lists = table.lists as Record<string, Entry[]>;

describe("selectSkills — shared/fixtures/skills/select.json", () => {
  it("limits are the ones the fixture was written for", () => {
    expect(limits.skillsRequestMaxBytes).toBe(131072);
  });

  it.each(table.cases.map((c) => [c.name, c] as const))("%s", (_, c) => {
    const rows = lists[c.list].map(fromEntry);
    const got = selectSkills(rows, c.place as skills.SkillWhere, c.chips);
    if ("error" in c.expect) {
      expect(got).toBeInstanceOf(AppError);
      expect(got).toMatchObject({ code: c.expect.error, params: c.expect.params });
    } else {
      expect(got).not.toBeInstanceOf(AppError);
      expect((got as skills.SkillRow[]).map((r) => r.name)).toEqual(c.expect.names);
    }
  });

  it("counts every fixture case", () => {
    expect(table.cases).toHaveLength(15);
  });

  it("shows the chip error field as catalog text in both languages (T14.5)", () => {
    const err = selectSkills([row("a")], "generate", ["missing"]) as AppError;
    expect(formatError(err)).toBe("E_FORMAT: 스킬 형식이 올바르지 않습니다 (켜져 있고 이 화면에서 쓰는 스킬만)");
    setLanguage("en");
    expect(formatError(err)).toBe("E_FORMAT: Skills: Check the format (only skills that are on and used on this screen).");
  });
});

describe("skillsOver", () => {
  const big = (name: string, bodyBytes: number) => row(name, { when: "auto", bodyBytes });

  it("blocks when the total is one byte over the limit, with the limit in KiB", () => {
    const err = skillsOver([big("a", 131072), row("b")], "generate", ["b"]);
    expect(err).toMatchObject({ code: "E_SKILL_TOTAL", params: { limit: "128" } });
  });

  it("passes at exactly the limit and with no skills", () => {
    expect(skillsOver([big("a", 131071), row("b")], "generate", ["b"])).toBeNull();
    expect(skillsOver([], "edit", [])).toBeNull();
  });
});

describe("candidates", () => {
  const rows = [
    row("copy-polish", { title: "Copy polish" }),
    row("sale-copy", { title: "Sale copy" }),
    row("muted", { enabled: false }),
    row("gen-only", { where: ["generate"] }),
    row("price-check", { title: "Price check", description: "copy" }),
  ];
  const names = (r: skills.SkillRow[]) => r.map((x) => x.name);

  it("lists enabled skills for this place in list order when the query is empty", () => {
    expect(names(candidates(rows, "edit", [], ""))).toEqual(["copy-polish", "sale-copy", "price-check"]);
    expect(names(candidates(rows, "generate", [], ""))).toEqual(["copy-polish", "sale-copy", "gen-only", "price-check"]);
  });

  it("filters by title or name ignoring case, not by description", () => {
    expect(names(candidates(rows, "edit", [], "COPY"))).toEqual(["copy-polish", "sale-copy"]);
    expect(names(candidates(rows, "edit", [], "check"))).toEqual(["price-check"]);
  });

  it("leaves out skills already picked as chips", () => {
    expect(names(candidates(rows, "edit", ["sale-copy"], "copy"))).toEqual(["copy-polish"]);
  });

  it("returns nothing when no title or name matches", () => {
    expect(candidates(rows, "edit", [], "9.99")).toEqual([]);
  });
});
