import { describe, expect, it } from "vitest";
import { fromSlider, shown, slider, step, ZOOM_MAX, ZOOM_MIN } from "./zoomRules";

describe("T23.1 배율 규칙", () => {
  it("손 배율 범위는 10~200", () => {
    expect([ZOOM_MIN, ZOOM_MAX]).toEqual([10, 200]);
  });

  it("표시 값은 반올림 정수 %, 맞춤 값은 범위 밖이어도 그대로", () => {
    expect(shown(0.314)).toBe(31);
    expect(shown(0.03)).toBe(3);
    expect(shown(2.5)).toBe(250);
  });

  it("−/+ 는 표시 정수에서 10 빼고 더한 뒤 끝에 붙임", () => {
    expect(step(0.314, 10)).toBe(41);
    expect(step(0.41, 10)).toBe(51);
    expect(step(0.51, -10)).toBe(41);
    expect(step(2, 10)).toBe(200);
    expect(step(0.15, -10)).toBe(10);
  });

  it("맞춤 3% 에서 + → 13, 250% 에서 − → 200", () => {
    expect(step(0.03, 10)).toBe(13);
    expect(step(2.5, -10)).toBe(200);
  });

  it("슬라이더 위치는 표시 값을 끝에 붙임", () => {
    expect(slider(0.03)).toBe(10);
    expect(slider(2.5)).toBe(200);
    expect(slider(0.57)).toBe(57);
  });

  it("슬라이더 값은 정수로 끝에 붙여 손 배율로", () => {
    expect(fromSlider(5)).toBe(10);
    expect(fromSlider(250)).toBe(200);
    expect(fromSlider(73)).toBe(73);
  });
});
