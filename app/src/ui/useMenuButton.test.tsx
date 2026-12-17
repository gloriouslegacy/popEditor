import { afterEach, describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import styles from "./Menu.module.css";
import { useMenuButton } from "./useMenuButton";

function Menu() {
  const m = useMenuButton(false);
  return (
    <div {...m.wrapProps}>
      <button {...m.buttonProps}>menu</button>
      {m.open && (
        <ul {...m.menuProps}>
          <li role="none">
            <button type="button" role="menuitem">
              a
            </button>
          </li>
          <li role="none">
            <button type="button" role="menuitemradio" aria-checked="false">
              b
            </button>
          </li>
        </ul>
      )}
    </div>
  );
}

/** 단추 아랫변(bottom)과 메뉴 높이를 정한다. 시험 창 높이는 jsdom 기본 768. */
const layout = (bottom: number, height: number) =>
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
    return DOMRect.fromRect(this.getAttribute("role") === "menu" ? { height } : { y: bottom - 32, height: 32 });
  });

afterEach(() => vi.restoreAllMocks());

describe("useMenuButton", () => {
  it("단추 아래 공간이 메뉴 높이보다 작으면 위로 열고, 넉넉하면 아래로 연다", async () => {
    expect(window.innerHeight).toBe(768);
    expect(styles.up).toBeTruthy();
    layout(700, 160);
    const { unmount } = render(<Menu />);
    await userEvent.click(screen.getByRole("button", { name: "menu" }));
    expect(screen.getByRole("menu")).toHaveClass(styles.up);
    unmount();

    layout(100, 160);
    render(<Menu />);
    await userEvent.click(screen.getByRole("button", { name: "menu" }));
    expect(screen.getByRole("menu")).toHaveClass(styles.menu);
    expect(screen.getByRole("menu")).not.toHaveClass(styles.up);
  });

  it("menuitemradio 도 항목: 열면 첫 항목, ↑↓ 로 돈다", async () => {
    render(<Menu />);
    await userEvent.click(screen.getByRole("button", { name: "menu" }));
    const a = screen.getByRole("menuitem", { name: "a" });
    const b = screen.getByRole("menuitemradio", { name: "b" });
    expect(a).toHaveFocus();
    await userEvent.keyboard("{ArrowDown}");
    expect(b).toHaveFocus();
    await userEvent.keyboard("{ArrowDown}");
    expect(a).toHaveFocus();
    await userEvent.keyboard("{ArrowUp}");
    expect(b).toHaveFocus();
  });
});
