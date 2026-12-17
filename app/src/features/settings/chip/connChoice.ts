import type { jobs, settings } from "../../../ipc";
import { statusKey } from "../connText";
import { effortsFor } from "../modelRules";

/** 생성·편집기에서 고른 연결(F22 자동 없음). */
export type ConnPick = settings.ConnId;

/** 이번 요청에 쓸 연결·모델·강도. model·effort null = 그 연결의 설정값(`기본`). */
export type ConnValue = { pick: ConnPick; model: string | null; effort: settings.Effort | null };

const GROUPS: settings.ConnRow["group"][] = ["sub", "key", "free"];

/** 칩을 띄운 곳(F22 칩 처음 값). */
export type PickPlace = "generate" | "editor";

/** 칩 처음 값(F22, T22.1): 생성 = 기본 AI, 편집기 = 마지막 연결이 direct 면 그것 아니면 기본 AI. 기본 AI 는 못 써도 그대로, 없으면 NO_DEFAULT. */
export function defaultPick(ov: settings.AiOverview, place: PickPlace, last: settings.ConnId | null): settings.ConnId | "NO_DEFAULT" {
  const lastUsable = place === "editor" && ov.conns.some((c) => c.id === last && c.direct);
  return (lastUsable ? last : ov.default) ?? "NO_DEFAULT";
}

/** 값 null 일 때 실제로 쓰일 모델: 설정값, CLI 기본값이면 null, http null 이면 첫 모델(백엔드 규칙). */
export const shownModel = (c: settings.ModelChoice, model: string | null): string | null =>
  model ?? c.model ?? (c.cliDefault ? null : (c.models[0] ?? null));

/**
 * 개요에 맞춘 값(T12.20 대체): 값이 없을 때만 처음 값(`defaultPick`, NO_DEFAULT 면 null).
 * 고른 연결은 못 쓰게 돼도 바꾸지 않고(F22), 모델·강도가 그 연결 목록에서 사라지면 null(그 연결 설정값). 그대로면 같은 객체.
 */
export function fitValue(ov: settings.AiOverview, value: ConnValue | null, place: PickPlace, last: settings.ConnId | null): ConnValue | null {
  if (!value) {
    const d = defaultPick(ov, place, last);
    return d === "NO_DEFAULT" ? null : { pick: d, model: null, effort: null };
  }
  const c = ov.conns.find((x) => x.id === value.pick)?.choice;
  const model = value.model && c?.models.includes(value.model) ? value.model : null;
  const effort = value.effort && c && effortsFor(c, shownModel(c, model)).includes(value.effort) ? value.effort : null;
  return model === value.model && effort === value.effort ? value : { ...value, model, effort };
}

/** 연결 메뉴 한 줄(F21 T21.9): 쓸 수 없으면 상태 글자 키, 쓸 수 있으면 null. */
export type MenuRow = { id: settings.ConnId; group: settings.ConnRow["group"]; usable: boolean; stateKey: string | null };

/** 연결 메뉴 줄: 7종 모두, 묶음은 구독 → API 키 → 무료, 묶음 안은 연결 표 순서. 쓸 수 있는지는 `direct`. */
export const menuRows = (ov: settings.AiOverview): MenuRow[] =>
  GROUPS.flatMap((group) =>
    ov.conns
      .filter((c) => c.group === group)
      .map((c) => ({ id: c.id, group, usable: c.direct, stateKey: c.direct ? null : statusKey(c) })),
  );

/** 이번 요청 choice: 고른 연결의 모델·강도 설정값, 연결 표에 없으면 null. */
export function requestChoice(ov: settings.AiOverview, pick: ConnPick): jobs.GenerateChoice | null {
  const conn = ov.conns.find((c) => c.id === pick);
  return conn ? { provider: pick, model: conn.choice.model, effort: conn.choice.effort } : null;
}
