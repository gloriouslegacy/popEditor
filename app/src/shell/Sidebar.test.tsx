import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { log } from "../ipc";
import { Sidebar } from "./Sidebar";
import { SCREENS } from "./screens";

afterEach(() => {
  vi.restoreAllMocks();
  localStorage.clear();
});

describe("Sidebar", () => {
  it("접기 버튼 다음에 등록표의 7개 화면을 순서대로 버튼으로 렌더한다", () => {
    render(<Sidebar current="home" onSelect={() => {}} />);
    const names = screen.getAllByRole("button").map((b) => b.textContent);
    expect(names).toEqual(["메뉴 접기", ...SCREENS.map((s) => s.label)]);
    expect(names).toHaveLength(8);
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

describe("메뉴 접기(T1.9)", () => {
  const show = () => render(<Sidebar current="home" onSelect={() => {}} />);
  const expectOpen = () => {
    expect(screen.getByRole("button", { name: "메뉴 접기" })).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByRole("navigation").className).not.toMatch(/min/);
  };
  const expectMin = () => {
    expect(screen.getByRole("button", { name: "메뉴 펼치기" })).toHaveAttribute("aria-expanded", "false");
    expect(screen.getByRole("navigation").className).toMatch(/min/);
  };

  it("처음은 펼침, 접거나 펼치면 다시 켜도 그대로이고 접혀도 버튼 이름은 남는다", async () => {
    show();
    expectOpen();
    await userEvent.click(screen.getByRole("button", { name: "메뉴 접기" }));
    expectMin();
    cleanup();
    show();
    expectMin();
    expect(screen.getByRole("button", { name: "프리셋" })).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "메뉴 펼치기" }));
    cleanup();
    show();
    expectOpen();
  });

  it("저장값이 이상하면 펼침", () => {
    localStorage.setItem("pe_menu", "MIN?");
    show();
    expectOpen();
  });

  it("저장값을 못 읽으면 펼침, 경고 로그 한 줄", () => {
    const warn = vi.spyOn(log, "warn").mockImplementation(() => {});
    vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
      throw new Error("denied");
    });
    show();
    expectOpen();
    expect(warn.mock.calls).toEqual([["menu state load failed cause=Error: denied"]]);
  });

  it("저장에 실패해도 접힌 채 두고 경고 로그 한 줄", async () => {
    const warn = vi.spyOn(log, "warn").mockImplementation(() => {});
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("quota");
    });
    show();
    await userEvent.click(screen.getByRole("button", { name: "메뉴 접기" }));
    expectMin();
    expect(warn.mock.calls).toEqual([["menu state save failed cause=Error: quota"]]);
  });
});
