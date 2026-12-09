import { describe, expect, it, vi } from "vitest";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { HomeScreen } from "./index";

function renderHome() {
  const navigate = vi.fn();
  render(<HomeScreen title="홈" navigate={navigate} />);
  return navigate;
}

describe("HomeScreen", () => {
  it("새 시안 만들기 → 시안 생성", async () => {
    const navigate = renderHome();
    await userEvent.click(screen.getByRole("button", { name: "새 시안 만들기" }));
    expect(navigate.mock.calls).toEqual([["generate"]]);
  });

  it("작업 흐름은 프리셋 고르기·시안 생성·편집·출력 순서이고 누르면 그 화면", async () => {
    const navigate = renderHome();
    const steps = within(screen.getByRole("list")).getAllByRole("button");
    ["프리셋 고르기", "시안 생성", "편집", "출력"].forEach((name, i) => expect(steps[i]).toHaveAccessibleName(new RegExp(`^${name} `)));
    for (const step of steps) await userEvent.click(step);
    expect(navigate.mock.calls).toEqual([["presets"], ["generate"], ["editor"], ["export"]]);
  });
});
