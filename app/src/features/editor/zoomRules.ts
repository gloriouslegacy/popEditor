/** 손 배율 범위(%) — 화면 배율이라 저장 형식 한계(limits)가 아니다(F23, s9 구조안 §2-2). */
export const ZOOM_MIN = 10;
export const ZOOM_MAX = 200;

const clamp = (n: number) => Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, n));

/** 표시 값 = 배율(1 = 100%)의 반올림 정수 %. 맞춤 값이면 범위 밖이어도 그대로. */
export const shown = (scale: number) => Math.round(scale * 100);

/** −/+ 한 번: 지금 표시 값에서 delta 를 더한 뒤 범위로 붙인 손 배율 %. */
export const step = (scale: number, delta: number) => clamp(shown(scale) + delta);

/** 슬라이더 위치: 표시 값을 범위 끝에 붙인 값. */
export const slider = (scale: number) => clamp(shown(scale));

/** 슬라이더 값 → 손 배율 %(정수, 범위로 붙임). */
export const fromSlider = (n: number) => clamp(Math.round(n));
