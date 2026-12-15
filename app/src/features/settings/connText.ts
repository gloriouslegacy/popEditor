import type { settings } from "../../ipc";
import { format } from "../../ui/messages";

type Conn = settings.ConnRow;
type SubState = NonNullable<Conn["state"]>;

/** 연결 이름(설정 카드 이름). */
export const connName = (id: settings.ConnId) => format(`L_CONN_${id.toUpperCase()}`);

/** 칩 이름(F12): 키 연결은 `<회사> 키`, 나머지는 설정 카드 이름. */
export const shortName = (c: Conn) => format(`L_CONN_${c.id.toUpperCase()}${c.group === "key" ? "_SHORT" : ""}`);

/** camelCase 구독 카드 상태 → 카탈로그 키(loginNeeded → L_SUB_LOGIN_NEEDED). */
export const subStateKey = (s: SubState) => `L_SUB_${s.replace(/[A-Z]/g, (c) => `_${c}`).toUpperCase()}`;

/** 연결 상태 글자의 카탈로그 키(배지·E_PROVIDER_UNUSABLE 공통, 백엔드 jobs select 와 같은 키).
 * 구독은 카드 상태 9종, 키·무료 연결은 쓸 수 있음·키 잠김·키 없음. */
export function statusKey({ state, direct, keyLocked }: Conn): string {
  if (state) return subStateKey(state);
  if (direct) return "L_AI_STATUS_USABLE";
  return keyLocked ? "L_AI_STATUS_KEY_LOCKED" : "L_AI_STATUS_KEY_MISSING";
}

/** 추론 강도 글자 키(low → L_AI_EFFORT_LOW). */
export const effortKey = (e: settings.Effort) => `L_AI_EFFORT_${e.toUpperCase()}`;

// shortcut: 모델 짧은 이름표(Opus 등)가 백엔드 catalog 에만 있어 모델 ID 를 그대로 보인다, 개요 choice 에 이름표 칸이 생기면 바꾼다.
/** 설정값 모델 표시: CLI 는 null = `CLI 기본값`, HTTP 는 null = 첫 모델(백엔드 규칙). */
export const modelLabel = (c: Conn) =>
  c.choice.model ?? (c.transport === "cli" ? format("L_AI_MODEL_DEFAULT") : (c.choice.models[0] ?? ""));
