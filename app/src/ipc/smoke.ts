import { call } from "./invoke";

/** R8 표식 `update` 값(v0.1.0 바이너리에 굳는 계약). */
export type SmokeUpdate = "none" | `available:${string}` | "failed" | "E_UPDATE_VERIFY" | "installing";

/** 첫 렌더 + 업데이트 확인 뒤 부른다. 스모크 모드가 아니면 백엔드가 아무것도 안 한다(R8). */
export const ready = (args: { screen: string; update: SmokeUpdate }): Promise<void> => call<void>("smoke_ready", args);
