import { describe, expect, it } from "vitest";
import { render } from "@testing-library/react";
import { Icon, type IconName } from "./Icon";

const MENU: IconName[] = ["home", "projects", "presets", "generate", "editor", "export", "settings"];
const ACTIONS: IconName[] = ["up", "down", "plus", "close", "warning", "right", "dots", "info", "book", "chevron-down"];
const EDITOR: IconName[] = ["stop", "fold", "panel", "sync", "undo", "bold", "check", "spark"];
const V030: IconName[] = ["minus", "search", "align-left", "align-center", "align-right"];
const NAMES = [...MENU, ...ACTIONS, ...EDITOR, ...V030];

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

  it("spark 는 generate 와 같은 모양이고 나머지는 아이콘마다 모양이 다르다", () => {
    expect(draw("spark").innerHTML).toBe(draw("generate").innerHTML);
    const shapes = NAMES.filter((name) => name !== "spark").map((name) => draw(name).innerHTML);
    expect(new Set(shapes).size).toBe(29);
  });

  it("stop 만 칠해서 그린다", () => {
    const filled = NAMES.filter((name) => draw(name).querySelector("path")?.getAttribute("fill"));
    expect(filled).toEqual(["stop"]);
    expect(draw("stop").querySelector("path")).toHaveAttribute("fill", "currentColor");
  });
});
