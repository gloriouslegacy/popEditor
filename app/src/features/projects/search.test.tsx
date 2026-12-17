import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { fonts, projects, type ListItem } from "../../ipc";
import type { Preset, ProjectMeta } from "../../domain";
import { format, setLanguage } from "../../ui/messages";
import { ProjectsScreen } from "./index";
import { keepSort } from "./projectQuery";

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  projects: { list: vi.fn(), rename: vi.fn(), remove: vi.fn(), open: vi.fn() },
  fonts: { list: vi.fn(), layout: vi.fn() },
  log: { error: vi.fn(), warn: vi.fn(), info: vi.fn() },
}));

const at = "2026-12-04T09:42:10+09:00";
const item = (id: string, name: string): ListItem => ({
  id,
  meta: { v: 1, id, name, updatedAt: at, createdAt: at, preset: { name: "본관 1F" } as Preset } as ProjectMeta,
});
const LATTE = item("aaaaaaaaaaaaaaaa", "봄 라떼");
const SALE = item("bbbbbbbbbbbbbbbb", "가을 세일");

const renderScreen = () => render(<ProjectsScreen title="프로젝트" navigate={vi.fn()} />);
const searchBox = () => screen.getByRole("searchbox", { name: format("L_PROJECTS_SEARCH") });
const sortBox = () => screen.getByRole("combobox", { name: format("L_PROJECTS_SORT") });
const cardIds = () => within(screen.getByTestId("projList")).getAllByRole("listitem").map((li) => li.dataset.testid);

beforeEach(() => {
  vi.mocked(projects.list).mockReset().mockResolvedValue([LATTE, SALE]);
  vi.mocked(projects.open).mockReset().mockResolvedValue(null);
  vi.mocked(fonts.list).mockResolvedValue([]);
});

// 정렬 값은 모듈 값이라 시험끼리 새지 않게 기본으로 되돌린다.
afterEach(() => keepSort("recent"));

describe("T25.4 정렬 유지·검색어 비움", () => {
  it("다른 화면에 갔다 와도 정렬은 같은 값, 검색어는 비어 있다", async () => {
    const first = renderScreen();
    await screen.findByTestId(`proj-${LATTE.id}`);
    expect(sortBox()).toHaveValue("recent");
    await userEvent.selectOptions(sortBox(), "name");
    expect(cardIds()).toEqual([`proj-${SALE.id}`, `proj-${LATTE.id}`]);
    await userEvent.type(searchBox(), "라떼");
    expect(cardIds()).toEqual([`proj-${LATTE.id}`]);
    first.unmount();

    renderScreen();
    await screen.findByTestId(`proj-${LATTE.id}`);
    expect(sortBox()).toHaveValue("name");
    expect(searchBox()).toHaveValue("");
    expect(cardIds()).toEqual([`proj-${SALE.id}`, `proj-${LATTE.id}`]);
  });
});

describe("T25.5 두 언어 문구", () => {
  it("en 이면 검색 칸·자리표시·정렬 상자·선택지·0개 안내·검색 지우기가 영어", async () => {
    setLanguage("en");
    renderScreen();
    await screen.findByTestId(`proj-${LATTE.id}`);
    const search = screen.getByRole("searchbox", { name: "Search" });
    expect(search).toHaveAttribute("placeholder", "Part of a name");
    const sort = screen.getByRole("combobox", { name: "Sort" });
    expect(within(sort).getAllByRole("option").map((o) => o.textContent)).toEqual(["Recently modified", "Name"]);
    await userEvent.type(search, "zzz");
    expect(screen.getByRole("heading", { name: "No matching projects." })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Clear search" })).toBeInTheDocument();
  });
});

describe("T25.3 검색 결과 0개", () => {
  it("맞는 이름이 없으면 0개 안내, 검색 지우기는 칸을 비우고 칸으로 포커스", async () => {
    renderScreen();
    await screen.findByTestId(`proj-${LATTE.id}`);
    await userEvent.type(searchBox(), "없는말");
    expect(screen.getByRole("heading", { name: format("I_PROJECTS_NO_MATCH") })).toBeInTheDocument();
    expect(screen.queryByTestId("projList")).not.toBeInTheDocument();
    expect(screen.queryByText(format("I_PROJECTS_EMPTY"))).not.toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: format("L_PROJECTS_SEARCH_CLEAR") }));
    expect(searchBox()).toHaveValue("");
    expect(searchBox()).toHaveFocus();
    expect(screen.queryByText(format("I_PROJECTS_NO_MATCH"))).not.toBeInTheDocument();
    expect(screen.getByTestId(`proj-${LATTE.id}`)).toBeInTheDocument();
    expect(screen.getByTestId(`proj-${SALE.id}`)).toBeInTheDocument();
  });

  it("프로젝트가 하나도 없으면 지금 빈 화면 그대로(0개 안내 없음)", async () => {
    vi.mocked(projects.list).mockResolvedValue([]);
    renderScreen();
    expect(await screen.findByRole("heading", { name: format("I_PROJECTS_EMPTY") })).toBeInTheDocument();
    expect(screen.queryByText(format("I_PROJECTS_NO_MATCH"))).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: format("L_PROJECTS_SEARCH_CLEAR") })).not.toBeInTheDocument();
  });
});
