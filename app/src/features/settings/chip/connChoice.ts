import type { jobs, settings } from "../../../ipc";

/** 생성·편집기에서 고른 연결. `"auto"` = 자동(구독 우선순위상 첫 연결됨). */
export type ConnPick = "auto" | settings.ConnId;

/** 팝업 한 묶음(F12): 구독 → API 키 → 무료. 빈 묶음은 없다. */
export type ConnGroup = { group: settings.ConnRow["group"]; conns: settings.ConnRow[] };

const GROUPS: settings.ConnRow["group"][] = ["sub", "key", "free"];

// direct 는 백엔드가 jobs select 와 같은 규칙(구독 연결됨·구독이 아닌 방식, 키·무료는 읽을 수 있는 키)으로 정한 값이다.
// 구독은 백엔드 board 처럼 우선순위(order)에 있는 것만, 그 순서로.
function usable(ov: settings.AiOverview, group: settings.ConnRow["group"]): settings.ConnRow[] {
  const ids = group === "sub" ? ov.order : ov.conns.filter((c) => c.group === group).map((c) => c.id);
  return ids.flatMap((id) => ov.conns.filter((c) => c.id === id && c.group === group && c.direct));
}

/** 쓸 수 있는 연결만 묶음별로(T12.12). */
export const usableGroups = (ov: settings.AiOverview): ConnGroup[] =>
  GROUPS.map((group) => ({ group, conns: usable(ov, group) })).filter((g) => g.conns.length > 0);

/** 자동이 고를 연결. 없거나 앞 순위가 확인 중이면 null. */
export const autoTarget = (ov: settings.AiOverview): settings.ConnRow | null =>
  ov.conns.find((c) => c.id === ov.auto) ?? null;

/** 기본 선택(T7.9·T12.20): 마지막 사용 연결이 쓸 수 있으면 그것 → 자동 대상이 있으면 자동 → 없으면 E_NO_PROVIDER. */
export function defaultPick(ov: settings.AiOverview, lastProvider: string | null): ConnPick | "E_NO_PROVIDER" {
  const last = usableGroups(ov)
    .flatMap((g) => g.conns)
    .find((c) => c.id === lastProvider);
  if (last) return last.id;
  return autoTarget(ov) ? "auto" : "E_NO_PROVIDER";
}

/** 이번 요청 choice: 고른 연결의 모델·강도 설정값, 자동이면 null(실행 대상의 설정값). */
export function requestChoice(ov: settings.AiOverview, pick: ConnPick): jobs.GenerateChoice | null {
  if (pick === "auto") return null;
  const conn = ov.conns.find((c) => c.id === pick);
  return conn ? { provider: pick, model: conn.choice.model, effort: conn.choice.effort } : null;
}
