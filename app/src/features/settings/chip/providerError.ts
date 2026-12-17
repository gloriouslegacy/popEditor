import type { settings } from "../../../ipc";
import { format, formatError } from "../../../ui/messages";
import { connName, statusKey } from "../connText";

/**
 * 연결 검사(F5 예외, F7 도 같음) — 백엔드 jobs select 와 같은 규칙: 고른 연결은 `direct` 일 때만 통과,
 * 아니면 E_PROVIDER_UNUSABLE(자동 전환 없음), 연결 표에 없는 id·고른 연결 없음(null, F22 자동 없음)은 E_NO_PROVIDER.
 * 첫 상태 확인 전(overview null·배지 확인 중)은 막지 않는다 — 실행 전 판정은 백엔드가 최종.
 */
export function providerError(ov: settings.AiOverview | null, provider: string | null): string | null {
  if (!ov || ov.connBadge.state === "checking") return null;
  if (provider === null) return formatError({ code: "E_NO_PROVIDER" });
  const conn = ov.conns.find((c) => c.id === provider);
  if (!conn) return formatError({ code: "E_NO_PROVIDER" });
  if (conn.direct) return null;
  return formatError({ code: "E_PROVIDER_UNUSABLE", params: { provider: connName(conn.id), status: format(statusKey(conn)) } });
}
