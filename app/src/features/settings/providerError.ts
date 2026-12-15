import type { settings } from "../../ipc";
import { format, formatError } from "../../ui/messages";
import { autoTarget } from "./connChoice";
import { statusKey } from "./ConnBadge";
import { connName } from "./KeyCard";

/**
 * 연결 검사(F5 예외, F7 도 같음) — 백엔드 jobs select 와 같은 규칙: 자동은 자동 대상(구독만)이 없으면 E_NO_PROVIDER,
 * 고른 연결은 `direct` 일 때만 통과, 아니면 E_PROVIDER_UNUSABLE(자동 전환 없음), 연결 표에 없는 id 는 E_NO_PROVIDER.
 * provider null 은 auto 가 true 면 자동, false 면 고른 연결 없음(늘 오류).
 * 첫 상태 확인 전(overview null·배지 확인 중)은 막지 않는다 — 실행 전 판정은 백엔드가 최종.
 */
export function providerError(ov: settings.AiOverview | null, provider: string | null, auto: boolean): string | null {
  if (!ov || ov.connBadge.state === "checking") return null;
  if (provider === null) return auto && autoTarget(ov) ? null : formatError({ code: "E_NO_PROVIDER" });
  const conn = ov.conns.find((c) => c.id === provider);
  if (!conn) return formatError({ code: "E_NO_PROVIDER" });
  if (conn.direct) return null;
  return formatError({ code: "E_PROVIDER_UNUSABLE", params: { provider: connName(conn.id), status: format(statusKey(conn)) } });
}
