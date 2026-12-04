import { call } from "./invoke";

/** 네트워크 실패는 throw 가 아니라 `failed` 로 온다(R4). */
export type UpdateCheck = { status: "none" } | { status: "available"; version: string } | { status: "failed" };

export const check = (): Promise<UpdateCheck> => call<UpdateCheck>("update_check");

/** 성공하면 앱이 재시작된다. 실패 = AppError(E_UPDATE_VERIFY | E_UPDATE_DOWNLOAD). */
export const install = (): Promise<void> => call<void>("update_install");
