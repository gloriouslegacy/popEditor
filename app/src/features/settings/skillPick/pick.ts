import { limits } from "../../../domain";
import { AppError, type skills } from "../../../ipc";
import { shownTitle } from "../skills/skillRules";

type Row = skills.SkillRow;
type Place = skills.SkillWhere;

/** 백엔드 `eq_ignore_ascii_case` 와 같게 ASCII 대문자만 낮춘다(켈빈 기호 등은 그대로). */
const asciiLower = (s: string): string => s.replace(/[A-Z]/g, (c) => c.toLowerCase());
const usable = (r: Row, place: Place): boolean => r.enabled && r.where.includes(place);

/** 팝업 후보(F15): 켜졌고 이 화면이 쓰는 곳이며 아직 칩이 아닌 스킬 중 제목·이름에 검색어가 든 것, 목록 순. */
export function candidates(rows: readonly Row[], place: Place, chips: readonly string[], query: string): Row[] {
  const q = query.toLowerCase();
  return rows.filter(
    (r) => usable(r, place) && !chips.includes(r.name) && [shownTitle(r), r.name].some((t) => t.toLowerCase().includes(q)),
  );
}

/**
 * 요청에 들어갈 스킬(백엔드 skills::select 와 같은 판정, shared/fixtures/skills/select.json 이 함께 막음).
 * `rows` 는 skills_list 순. 켜진 스스로 쓰기 중 쓰는 곳이 맞는 것 → 칩만으로 고른 것(고른 순), 같은 스킬은 한 번.
 * 칩이 없는 이름·꺼짐·쓰는 곳 불일치는 E_FORMAT, 본문 바이트 합이 상한을 넘으면 E_SKILL_TOTAL.
 */
export function selectSkills(rows: readonly Row[], place: Place, chips: readonly string[]): Row[] | AppError {
  const out = rows.filter((r) => r.when === "auto" && usable(r, place));
  for (const chip of chips) {
    const skill = rows.find((r) => asciiLower(r.name) === asciiLower(chip));
    if (!skill || !usable(skill, place)) {
      return new AppError("E_FORMAT", "skills_select E_FORMAT", { field: "L_FIELD_SKILLS", example: "L_SKILL_CHIP_EXAMPLE" });
    }
    if (!out.some((o) => o.name === skill.name)) out.push(skill);
  }
  const max = limits.skillsRequestMaxBytes;
  if (out.reduce((sum, r) => sum + r.bodyBytes, 0) > max) {
    return new AppError("E_SKILL_TOTAL", "skills_select E_SKILL_TOTAL", { limit: String(max >> 10) });
  }
  return out;
}

/** 만들기·보내기를 막을 오류(합계 초과·쓸 수 없는 칩), 보낼 수 있으면 null. */
export function skillsOver(rows: readonly Row[], place: Place, chips: readonly string[]): AppError | null {
  const picked = selectSkills(rows, place, chips);
  return picked instanceof AppError ? picked : null;
}
