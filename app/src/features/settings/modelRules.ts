import type { settings } from "../../ipc";

type Effort = settings.Effort;

/** 백엔드 `Effort` 선언 순서 = 강도 순서. */
const ORDER: Effort[] = ["low", "medium", "high", "xhigh", "max"];
const rank = (e: Effort) => ORDER.indexOf(e);

/** 그 모델이 지원하는 강도(F18). 모델별 칸이 없으면 연결 공통 강도. */
export const effortsFor = (choice: settings.ModelChoice, model: string | null): Effort[] =>
  (model === null ? undefined : choice.effortsByModel?.[model]) ?? choice.efforts;

// 백엔드 `lowered` 와 같은 낮춤이되 강도 없는 목록이면 null(F18 무결성: 강도 없는 바탕은 null 만), null 이면 `medium` 에서 맞춘다(F18 13행).
export function fitEffort(levels: Effort[], effort: Effort | null): Effort | null {
  if (levels.length === 0) return null;
  const e = effort ?? "medium";
  if (levels.includes(e)) return e;
  const below = levels.filter((l) => rank(l) < rank(e)).sort((a, b) => rank(b) - rank(a));
  return below[0] ?? levels[0];
}
