import type { settings } from "../../ipc";
import { format, formatError } from "../../ui/messages";
import { statusKey } from "./ConnBadge";

/**
 * 제공자 검사(F5 예외, F7 도 같음): 쓸 제공자가 없으면 E_NO_PROVIDER, 고른 제공자가 사용 불가면 E_PROVIDER_UNUSABLE(자동 전환 없음).
 * provider null 은 auto 가 true 면 자동(F2 기본 제공자, 없을 때만 오류), false 면 고른 제공자 없음(늘 오류).
 * 첫 상태 확인 전(overview null·badge checking)은 막지 않는다 — 실행 전 판정은 백엔드가 최종.
 */
export function providerError(ov: settings.AiOverview | null, provider: string | null, auto: boolean): string | null {
  if (!ov || ov.badge === "checking") return null;
  if (provider === null) return auto && ov.defaultProvider !== null ? null : formatError({ code: "E_NO_PROVIDER" });
  const row = ov.rows.find((r) => r.id === provider);
  if (!row?.unusableReason) return null;
  return formatError({ code: "E_PROVIDER_UNUSABLE", params: { provider: row.displayName, status: format(statusKey(row)) } });
}
