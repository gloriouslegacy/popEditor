import { describe, expect, it } from "vitest";
import { render } from "@testing-library/react";
import { Icon, type IconName } from "./Icon";

const MENU: IconName[] = ["home", "projects", "presets", "generate", "editor", "export", "settings"];
const ACTIONS: IconName[] = ["up", "down", "plus", "close", "warning", "right", "dots", "info", "book", "chevron-down"];
const NAMES = [...MENU, ...ACTIONS];

const draw = (name: IconName) => render(<Icon name={name} />).container.querySelector("svg")!;

describe("Icon", () => {
  it.each(NAMES)("%s 를 16px·선 1.5px·currentColor 로 그리고 접근성 이름에서 뺀다", (name) => {
    const svg = draw(name);
    expect(svg).toHaveAttribute("width", "16");
    expect(svg).toHaveAttribute("height", "16");
    expect(svg).toHaveAttribute("stroke", "currentColor");
    expect(svg).toHaveAttribute("stroke-width", "1.5");
    expect(svg).toHaveAttribute("aria-hidden", "true");
    expect(svg.querySelector("path")?.getAttribute("d")).toBeTruthy();
  });

  it("아이콘마다 모양이 다르다", () => {
    const shapes = NAMES.map((name) => draw(name).innerHTML);
    expect(new Set(shapes).size).toBe(17);
  });
});
