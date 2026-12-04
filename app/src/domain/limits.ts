import raw from "../../shared/limits.json";

/** 수치 한계 단일 원천(app/shared/limits.json). 키마다 number, 읽기 전용. */
export const limits = Object.freeze(raw);

export type Limits = typeof limits;
