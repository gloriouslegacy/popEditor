import { describe, expect, it } from "vitest";
import css from "./tokens.css?raw";

function block(selector: string): string {
  const start = css.indexOf(`${selector} {`);
  expect(start).toBeGreaterThanOrEqual(0);
  return css.slice(start, css.indexOf("}", start));
}

function value(body: string, name: string): string | undefined {
  return body.match(new RegExp(`${name}:\\s*([^;]+);`))?.[1].trim();
}

// T21.4 — 그림자·캔버스 바탕은 글자 대비 대상이 아니라 두 테마에 ui.md 값이 있는지만 본다.
describe("tokens 두 테마", () => {
  const dark = block(":root");
  const light = block(':root[data-theme="light"]');

  it.each([
    ["--well", "#262627", "#e4e4e8"],
    ["--shadow-pop", "0 4px 16px rgba(0, 0, 0, 0.4)", "0 4px 16px rgba(0, 0, 0, 0.16)"],
    ["--shadow-card", "0 2px 8px rgba(0, 0, 0, 0.24)", "0 2px 8px rgba(0, 0, 0, 0.06)"],
  ])("%s", (name, darkValue, lightValue) => {
    expect(value(dark, name)).toBe(darkValue);
    expect(value(light, name)).toBe(lightValue);
  });
});
