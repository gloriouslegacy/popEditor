import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { TopNav } from "./TopNav";
import { SCREENS } from "./screens";

describe("TopNav 상단 탭 줄(T1.9)", () => {
  it("등록표 순서대로 6개 화면 다음 끝에 설정, 접기 버튼은 없다", () => {
    render(<TopNav current="home" onSelect={() => {}} />);
    const names = screen.getAllByRole("button").map((b) => b.textContent);
    expect(names).toEqual(["홈", "프로젝트", "프리셋", "시안 생성", "편집", "출력", "설정"]);
    expect(names).toEqual(SCREENS.map((s) => s.label));
    expect(screen.queryByRole("button", { name: /메뉴/ })).not.toBeInTheDocument();
  });

  it("설정만 오른쪽 끝으로 민다", () => {
    render(<TopNav current="home" onSelect={() => {}} />);
    const pushed = screen.getAllByRole("button").filter((b) => /end/.test(b.className));
    expect(pushed.map((b) => b.textContent)).toEqual(["설정"]);
  });

  it("nav 에 카탈로그 L_NAV 이름을 붙인다", () => {
    render(<TopNav current="home" onSelect={() => {}} />);
    expect(screen.getByRole("navigation", { name: "화면 이동" })).toBeInTheDocument();
  });

  it("클릭하면 onSelect(id) 를 부른다", async () => {
    const onSelect = vi.fn();
    render(<TopNav current="home" onSelect={onSelect} />);
    await userEvent.click(screen.getByRole("button", { name: "프리셋" }));
    await userEvent.click(screen.getByRole("button", { name: "설정" }));
    expect(onSelect.mock.calls).toEqual([["presets"], ["settings"]]);
  });

  it("키보드 Tab 으로 탭을 차례로 옮기고 Enter 로 고른다", async () => {
    const onSelect = vi.fn();
    render(<TopNav current="home" onSelect={onSelect} />);
    await userEvent.tab();
    expect(screen.getByRole("button", { name: "홈" })).toHaveFocus();
    await userEvent.tab();
    expect(screen.getByRole("button", { name: "프로젝트" })).toHaveFocus();
    await userEvent.keyboard("{Enter}");
    expect(onSelect.mock.calls).toEqual([["projects"]]);
  });

  it("현재 화면만 aria-current=page 로 강조한다", () => {
    render(<TopNav current="editor" onSelect={() => {}} />);
    expect(screen.getByRole("button", { name: "편집" })).toHaveAttribute("aria-current", "page");
    expect(screen.getAllByRole("button", { current: "page" })).toHaveLength(1);
  });
});
