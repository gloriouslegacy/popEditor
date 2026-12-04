import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Sidebar } from "./Sidebar";
import { SCREENS } from "./screens";

describe("Sidebar", () => {
  it("등록표의 7개 화면을 순서대로 버튼으로 렌더한다", () => {
    render(<Sidebar current="home" onSelect={() => {}} />);
    const names = screen.getAllByRole("button").map((b) => b.textContent);
    expect(names).toEqual(SCREENS.map((s) => `${s.icon}${s.label}`));
    expect(names).toHaveLength(7);
  });

  it("nav 에 카탈로그 L_NAV 이름을 붙인다", () => {
    render(<Sidebar current="home" onSelect={() => {}} />);
    expect(screen.getByRole("navigation", { name: "화면 이동" })).toBeInTheDocument();
  });

  it("클릭하면 onSelect(id) 를 부른다", async () => {
    const onSelect = vi.fn();
    render(<Sidebar current="home" onSelect={onSelect} />);
    await userEvent.click(screen.getByRole("button", { name: "프리셋" }));
    await userEvent.click(screen.getByRole("button", { name: "설정" }));
    expect(onSelect.mock.calls).toEqual([["presets"], ["settings"]]);
  });

  it("현재 화면만 aria-current=page 로 강조한다", () => {
    render(<Sidebar current="editor" onSelect={() => {}} />);
    expect(screen.getByRole("button", { name: "편집" })).toHaveAttribute("aria-current", "page");
    expect(screen.getAllByRole("button", { current: "page" })).toHaveLength(1);
  });
});
