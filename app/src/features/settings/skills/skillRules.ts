import { limits } from "../../../domain";
import { AppError, type skills } from "../../../ipc";
import { format } from "../../../ui/messages";

/** UTF-8 한 글자의 최대 바이트 — 백엔드 commands_input 이 글자 수를 세기 전에 바이트로 먼저 거른다. */
const MAX_CHAR_BYTES = 4;
const NAME = /^[a-z0-9]+(-[a-z0-9]+)*$/;
const DEVICE = /^(con|nul|aux|prn|com[1-9]|lpt[1-9])$/;
/** 제어 문자(Cc)와 글자 방향을 바꾸는 서식 문자 — 백엔드 rules `banned` 와 같은 집합. */
const BANNED = new RegExp("[\\p{Cc}\\u200e\\u200f\\u202a-\\u202e\\u2066-\\u2069]", "u");
/** Rust `str::trim` 의 White_Space(JS `trim` 과 달리 U+FEFF 를 빼지 않는다). */
const SPACE = "[\\t-\\r \\u0085\\u00a0\\u1680\\u2000-\\u200a\\u2028\\u2029\\u202f\\u205f\\u3000]+";
const EDGE_SPACE = new RegExp(`^${SPACE}|${SPACE}$`, "gu");

const chars = (s: string): number => [...s].length;
const bytes = (s: string): number => new TextEncoder().encode(s).length;
const fail = (code: string, params: Record<string, string> = {}): AppError =>
  new AppError(code, `skills_save ${code}`, params);
const formatError = (field: string, example: string): AppError => fail("E_FORMAT", { field, example });
const rangeError = (field: string, min: number, max: number): AppError =>
  fail("E_RANGE", { field, min: String(min), max: String(max) });
const within = (field: string, n: number, min: number, max: number): AppError | null =>
  n >= min && n <= max ? null : rangeError(field, min, max);

/** 쓰는 곳 1~2개, `generate`·`edit` 를 한 번씩만(백엔드 commands_input `place`). */
function checkWhere(where: readonly string[]): AppError | null {
  if (where.length < 1 || where.length > 2) return rangeError("where", 1, 2);
  return new Set(where).size === where.length ? null : formatError("where", "generate");
}

/** 바이트 상한을 글자 규칙보다 먼저(백엔드 commands_input `to_meta` 순서). 이름도 `name_arg` 처럼 UTF-8 바이트로 잰다. */
function checkBytes(s: skills.SkillInput): AppError | null {
  const { skillTitleMaxChars: title, skillDescriptionMaxChars: desc, skillBodyMaxBytes: body } = limits;
  if (bytes(s.name) > limits.skillNameMaxChars) return formatError("name", "L_SKILL_NAME_EXAMPLE");
  if (bytes(s.title) > title * MAX_CHAR_BYTES) return rangeError("title", 1, title);
  if (bytes(s.description) > desc * MAX_CHAR_BYTES) return rangeError("description", 0, desc);
  if (bytes(s.body) > body) return rangeError("body", 1, body);
  return checkWhere(s.where);
}

/** 이름 → 제목 → 설명 → 본문 순으로 처음 어긋난 칸 하나(백엔드 rules `check`). */
function checkFields(s: skills.SkillInput, builtinNames: readonly string[]): AppError | null {
  if (builtinNames.includes(s.name)) return fail("E_DUP_NAME");
  const device = DEVICE.test(s.name);
  if (device || !NAME.test(s.name)) return formatError("name", device ? "L_SKILL_NAME_RESERVED" : "L_SKILL_NAME_EXAMPLE");
  if (BANNED.test(s.title)) return formatError("title", "L_SKILL_TEXT_EXAMPLE");
  const title = within("title", chars(s.title.replace(EDGE_SPACE, "")), 1, limits.skillTitleMaxChars);
  if (title) return title;
  if (BANNED.test(s.description)) return formatError("description", "L_SKILL_TEXT_EXAMPLE");
  const description = within("description", chars(s.description), 0, limits.skillDescriptionMaxChars);
  return description ?? within("body", bytes(s.body), 1, limits.skillBodyMaxBytes);
}

/**
 * 저장 폼 사전 검사(F15 무결성). 백엔드 skills_save 와 같은 코드·params 의 첫 오류, 맞으면 null.
 * 화면 안내용이고 저장 경계 검사는 백엔드가 다시 한다. params 에 사용자 값은 싣지 않는다.
 */
export const checkSkill = (input: skills.SkillInput, builtinNames: readonly string[]): AppError | null =>
  checkBytes(input) ?? checkFields(input, builtinNames);

/** 목록에 보이는 제목·설명 — 기본 스킬은 화면 언어의 문구 키 글(F14). */
export const shownTitle = (row: skills.SkillRow): string => (row.titleKey ? format(row.titleKey) : row.title);
export const shownDescription = (row: skills.SkillRow): string =>
  row.descriptionKey ? format(row.descriptionKey) : row.description;

/** 검색칸(F15): 앞뒤 공백을 뺀 글이 제목·이름·설명 중 하나에 들어 있으면 남김, 대소문자 무시. 빈 글이면 전부. */
export function filterSkills(rows: readonly skills.SkillRow[], query: string): skills.SkillRow[] {
  const q = query.trim().toLowerCase();
  if (!q) return [...rows];
  return rows.filter((r) => [shownTitle(r), r.name, shownDescription(r)].some((t) => t.toLowerCase().includes(q)));
}

/**
 * 복제 이름(F15): `<이름>-copy`, 겹치면 `-copy-2`·`-copy-3`… 비교는 대소문자 무시.
 * 이름 상한을 넘으면 원래 이름 뒤쪽을 잘라 붙이고, 잘린 끝 `-` 는 뺀다(s56-structure §2-3).
 */
export function copyName(name: string, existing: readonly string[]): string {
  const taken = new Set(existing.map((n) => n.toLowerCase()));
  for (let n = 1; ; n += 1) {
    const suffix = n === 1 ? "-copy" : `-copy-${n}`;
    const base = name.slice(0, limits.skillNameMaxChars - suffix.length).replace(/-+$/, "");
    const candidate = `${base}${suffix}`;
    if (!taken.has(candidate.toLowerCase())) return candidate;
  }
}
