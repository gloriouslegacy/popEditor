import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { fonts, projects, type ListItem } from "../../ipc";
import type { Preset, ProjectMeta } from "../../domain";
import { format } from "../../ui/messages";
import { ProjectsScreen } from "./index";

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  projects: { list: vi.fn(), rename: vi.fn(), remove: vi.fn(), open: vi.fn() },
  fonts: { list: vi.fn(), layout: vi.fn() },
  log: { error: vi.fn(), warn: vi.fn(), info: vi.fn() },
}));

const A = "aaaaaaaaaaaaaaaa";
const BROKEN = "cccccccccccccccc";
const at = "2026-12-04T09:42:10+09:00";
const SALE: ListItem = {
  id: A,
  meta: { v: 1, id: A, name: "가을 정기세일", updatedAt: at, createdAt: at, preset: { name: "본관 1F" } as Preset } as ProjectMeta,
};
const BROKEN_ITEM: ListItem = { id: BROKEN, meta: null };

beforeEach(() => {
  vi.mocked(projects.list).mockReset().mockResolvedValue([SALE, BROKEN_ITEM]);
  vi.mocked(projects.open).mockReset().mockResolvedValue(null);
  vi.mocked(fonts.list).mockResolvedValue([]);
});

const cardOf = async (id: string) => {
  render(<ProjectsScreen title="프로젝트" navigate={vi.fn()} />);
  return screen.findByTestId(`proj-${id}`);
};

describe("T21.2 프로젝트 카드 ⋯ 메뉴", () => {
  it("⋯ 를 누르면 메뉴가 열리고 이름 변경·삭제, 첫 항목에 포커스", async () => {
    const card = await cardOf(A);
    const more = within(card).getByRole("button", { name: "가을 정기세일 더 보기" });
    expect(more).toHaveAttribute("aria-haspopup", "menu");
    expect(within(card).queryByRole("menu")).not.toBeInTheDocument();
    await userEvent.click(more);
    expect(more).toHaveAttribute("aria-expanded", "true");
    const items = within(within(card).getByRole("menu")).getAllByRole("menuitem");
    expect(items.map((it) => it.textContent)).toEqual(["이름 바꾸기", "삭제"]);
    expect(items[0]).toHaveFocus();
  });

  it("이름 변경 → 이름 창(지금 이름)", async () => {
    const card = await cardOf(A);
    await userEvent.click(within(card).getByRole("button", { name: /더 보기$/ }));
    await userEvent.click(within(card).getByRole("menuitem", { name: "이름 바꾸기" }));
    expect(within(screen.getByTestId("renameDlg")).getByLabelText("프로젝트 이름")).toHaveValue("가을 정기세일");
    expect(within(card).queryByRole("menu")).not.toBeInTheDocument();
  });

  it("삭제 → 확인창 본문은 이름 아래 안내 키마다 한 문단", async () => {
    const card = await cardOf(A);
    await userEvent.click(within(card).getByRole("button", { name: /더 보기$/ }));
    await userEvent.click(within(card).getByRole("menuitem", { name: "삭제" }));
    const texts = [...screen.getByTestId("delDlg").querySelectorAll("p")].map((p) => p.textContent);
    expect(texts).toEqual(["가을 정기세일", format("I_PROJECT_DELETE"), format("I_PROJECT_DELETE_KEEP")]);
    expect(projects.remove).not.toHaveBeenCalled();
  });

  it("손상 카드는 삭제만", async () => {
    const card = await cardOf(BROKEN);
    await userEvent.click(within(card).getByRole("button", { name: "열 수 없음 더 보기" }));
    expect(within(card).getAllByRole("menuitem").map((it) => it.textContent)).toEqual(["삭제"]);
  });

  it("키보드: ↓↑ 순환, Esc 는 닫고 ⋯ 로, Enter 로 고름", async () => {
    const card = await cardOf(A);
    const more = within(card).getByRole("button", { name: /더 보기$/ });
    more.focus();
    await userEvent.keyboard("{Enter}");
    const [rename, remove] = within(card).getAllByRole("menuitem");
    expect(rename).toHaveFocus();
    await userEvent.keyboard("{ArrowDown}");
    expect(remove).toHaveFocus();
    await userEvent.keyboard("{ArrowDown}");
    expect(rename).toHaveFocus();
    await userEvent.keyboard("{ArrowUp}");
    expect(remove).toHaveFocus();
    await userEvent.keyboard("{Escape}");
    expect(within(card).queryByRole("menu")).not.toBeInTheDocument();
    expect(more).toHaveFocus();

    await userEvent.keyboard("{Enter}{ArrowDown}{Enter}");
    expect(screen.getByTestId("delDlg")).toBeInTheDocument();
  });
});
