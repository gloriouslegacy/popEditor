// T15.1~T15.3(화면: 추가 네 경로·붙여넣기 2MB 오류·같은 이름 덮어쓰기 확인)·T15.14(안내: 건너뛴 파일 수·고쳐 받음) · 진행 중 잠금·키보드.
import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { skills } from "../../../ipc";

const m = vi.hoisted(() => ({
  list: vi.fn(),
  importFolder: vi.fn(),
  importZip: vi.fn(),
  importText: vi.fn(),
  importLink: vi.fn(),
}));
vi.mock("../../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../../ipc")>()),
  skills: m,
}));

const row = (name: string, title = name): skills.SkillRow => ({
  name,
  title,
  description: "",
  when: "manual",
  where: ["generate", "edit"],
  enabled: true,
  builtin: false,
  bodyBytes: 1,
});
const MINE = row("brand-tone", "우리 매장 말투");
const NEW = row("menu-board", "메뉴판 문구");
const result = (over: Partial<skills.ImportResult> = {}): skills.ImportResult => ({
  status: "saved",
  name: NEW.name,
  row: NEW,
  skipped: 0,
  fixed: false,
  ...over,
});
const SKILL_MD = "---\nname: menu-board\ndescription: menu\n---\nbody\n";

function later<T>() {
  let resolve!: (v: T) => void;
  const promise = new Promise<T>((r) => (resolve = r));
  return { promise, resolve };
}

async function show() {
  vi.resetModules();
  const { SkillsSection } = await import("./SkillsSection");
  const { AppError } = await import("../../../ipc");
  m.list.mockResolvedValue([MINE]);
  await act(async () => {
    render(<SkillsSection />);
  });
  return { fail: (code: string, params: Record<string, string> = {}) => new AppError(code, `x ${code}`, params) };
}

/** 진행 중에는 창의 가져오기 단추와 이름이 같아(가져오는 중…) 메뉴 단추 표시로 찾는다. */
const addButton = () => screen.getByTestId("skillsSection").querySelector<HTMLElement>('[aria-haspopup="menu"]:not([aria-label])')!;
const choose = async (name: string) => {
  await userEvent.click(addButton());
  await userEvent.click(screen.getByRole("menuitem", { name }));
};
const lines = () => [...screen.getByRole("status").querySelectorAll("p")].map((p) => p.textContent);

beforeEach(() => Object.values(m).forEach((f) => f.mockReset()));

describe("추가 메뉴(T15.1 화면)", () => {
  it("네 항목, Enter 로 열면 첫 항목·↓↑ 로 돌고, Esc 는 메뉴만 닫고 단추로", async () => {
    await show();
    const add = addButton();
    expect(add).toHaveAttribute("aria-haspopup", "menu");
    act(() => add.focus());
    await userEvent.keyboard("{Enter}");
    const items = within(screen.getByRole("menu", { name: "가져오기" })).getAllByRole("menuitem");
    expect(items.map((b) => b.textContent)).toEqual(["폴더 고르기", "zip 파일 고르기", "글 붙여넣기", "공개 GitHub 스킬 폴더 링크"]);
    expect(items[0]).toHaveFocus();
    await userEvent.keyboard("{ArrowUp}");
    expect(items[3]).toHaveFocus();
    await userEvent.keyboard("{ArrowDown}{ArrowDown}");
    expect(items[1]).toHaveFocus();

    const onDoc = vi.fn();
    document.addEventListener("keydown", onDoc);
    await userEvent.keyboard("{Escape}");
    document.removeEventListener("keydown", onDoc);
    expect(onDoc).not.toHaveBeenCalled();
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    expect(add).toHaveFocus();
  });

  it("폴더: 저장되면 목록을 다시 읽고 안내 + 건너뛴 파일 수(T15.2), 취소(null)면 아무것도 안 함", async () => {
    await show();
    m.importFolder.mockResolvedValueOnce(null);
    await choose("폴더 고르기");
    expect(m.importFolder).toHaveBeenCalledTimes(1);
    expect(m.list).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();

    m.importFolder.mockResolvedValueOnce(result({ skipped: 3 }));
    m.list.mockResolvedValueOnce([MINE, NEW]);
    act(() => addButton().focus());
    await userEvent.keyboard("{Enter}{Enter}");
    expect(m.importFolder).toHaveBeenCalledTimes(2);
    expect(m.list).toHaveBeenCalledTimes(2);
    expect(lines()).toEqual(["메뉴판 문구 스킬을 가져왔습니다.", "3개 파일은 가져오지 않았습니다."]);
    expect(screen.getByTestId("skill_menu-board")).toBeInTheDocument();
  });

  it("zip: 고쳐 받았으면 그 안내(T15.14), 실패면 안내 상자에 오류(칸 이름은 화면 언어)", async () => {
    const { fail } = await show();
    m.importZip.mockResolvedValueOnce(result({ fixed: true }));
    await choose("zip 파일 고르기");
    expect(lines()).toEqual(["메뉴판 문구 스킬을 가져왔습니다.", "일부 칸을 고쳐서 가져왔습니다."]);

    m.importZip.mockRejectedValueOnce(fail("E_TOO_MANY", { field: "entries", n: "20000" }));
    await choose("zip 파일 고르기");
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
    expect(screen.getByRole("alert")).toHaveTextContent("E_TOO_MANY: 항목은(는) 최대 20000개입니다");
  });
});

describe("붙여넣기·링크 창(T15.1 화면)", () => {
  it("붙여넣기: 여러 줄 글을 그대로 보내고, 2MB 오류는 창 안 칸 아래(넣은 글 유지)", async () => {
    const { fail } = await show();
    await choose("글 붙여넣기");
    const dialog = screen.getByRole("dialog", { name: "글 붙여넣기" });
    const box = within(dialog).getByLabelText("SKILL.md 내용");
    expect(box.tagName).toBe("TEXTAREA");
    expect(box).toHaveFocus();
    await userEvent.paste(SKILL_MD);
    m.importText.mockRejectedValueOnce(fail("E_FILE_SIZE", { file: "SKILL.md", limit: "2" }));
    await userEvent.click(within(dialog).getByRole("button", { name: "가져오기" }));
    expect(m.importText).toHaveBeenCalledWith(SKILL_MD);
    expect(dialog).toHaveTextContent("E_FILE_SIZE: SKILL.md: 2MB 를 넘습니다");
    expect(box).toHaveAttribute("aria-invalid", "true");
    expect(box).toHaveValue(SKILL_MD);
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();

    m.importText.mockResolvedValueOnce(result());
    await userEvent.click(within(dialog).getByRole("button", { name: "가져오기" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(lines()).toEqual(["메뉴판 문구 스킬을 가져왔습니다."]);
    expect(addButton()).toHaveFocus();
  });

  it("링크: 한 줄 칸, 앞뒤 공백 빼고 보냄 · 찾을 수 없음은 창 안 · Esc·취소는 창만 닫음", async () => {
    const { fail } = await show();
    await choose("공개 GitHub 스킬 폴더 링크");
    const dialog = screen.getByRole("dialog", { name: "공개 GitHub 스킬 폴더 링크" });
    const input = within(dialog).getByLabelText("스킬 폴더 링크");
    expect(input).toHaveAttribute("type", "url");
    expect(input).toHaveFocus();
    await userEvent.type(input, " https://github.com/o/r/tree/main/missing ");
    m.importLink.mockRejectedValueOnce(fail("E_SKILL_NOT_FOUND"));
    await userEvent.keyboard("{Enter}");
    expect(m.importLink).toHaveBeenCalledWith("https://github.com/o/r/tree/main/missing");
    expect(dialog).toHaveTextContent("E_SKILL_NOT_FOUND");

    const onDoc = vi.fn();
    document.addEventListener("keydown", onDoc);
    await userEvent.keyboard("{Escape}");
    document.removeEventListener("keydown", onDoc);
    expect(onDoc).not.toHaveBeenCalled();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(screen.getByTestId("skillsSection")).toBeInTheDocument();
  });

  it("진행 중(링크 받기)에는 가져오기·취소·Esc·추가 메뉴를 막고 진행 글을 보인다", async () => {
    await show();
    await choose("공개 GitHub 스킬 폴더 링크");
    const dialog = screen.getByRole("dialog");
    await userEvent.type(within(dialog).getByRole("textbox"), "https://github.com/o/r/tree/main/a");
    const pending = later<skills.ImportResult>();
    m.importLink.mockReturnValueOnce(pending.promise);
    await userEvent.click(within(dialog).getByRole("button", { name: "가져오기" }));
    const go = within(dialog).getByRole("button", { name: "가져오는 중…" });
    expect(go).toHaveAttribute("aria-disabled", "true");
    expect(within(dialog).getByRole("button", { name: "취소" })).toHaveAttribute("aria-disabled", "true");
    await userEvent.click(go);
    await userEvent.click(within(dialog).getByRole("button", { name: "취소" }));
    await userEvent.keyboard("{Escape}");
    expect(screen.getByRole("dialog")).toBeInTheDocument();
    expect(m.importLink).toHaveBeenCalledTimes(1);
    expect(addButton()).toHaveAttribute("aria-disabled", "true");
    expect(addButton()).toHaveTextContent("가져오는 중…");
    expect(screen.getByRole("switch", { name: "우리 매장 말투 켜기" })).toHaveAttribute("aria-disabled", "true");

    await act(async () => pending.resolve(result()));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(addButton()).toHaveTextContent("가져오기");
  });
});

describe("같은 이름(T15.3 화면)", () => {
  it("exists → 확인 → 받은 글을 importText(text, true) 로, 안내는 첫 응답의 건너뛴 수·고쳐 받음", async () => {
    await show();
    m.importFolder.mockResolvedValueOnce(result({ status: "exists", row: undefined, text: SKILL_MD, skipped: 2, fixed: true }));
    await choose("폴더 고르기");
    const ask = screen.getByRole("dialog", { name: "같은 이름의 스킬이 있습니다" });
    expect(ask).toHaveTextContent("같은 이름의 스킬 menu-board이(가) 있습니다. 덮어쓸까요?");
    expect(m.list).toHaveBeenCalledTimes(1);

    m.importText.mockResolvedValueOnce(result());
    await userEvent.click(within(ask).getByRole("button", { name: "덮어쓰기" }));
    expect(m.importText).toHaveBeenCalledWith(SKILL_MD, true);
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(lines()).toEqual([
      "메뉴판 문구 스킬을 가져왔습니다.",
      "2개 파일은 가져오지 않았습니다.",
      "일부 칸을 고쳐서 가져왔습니다.",
    ]);
    expect(m.list).toHaveBeenCalledTimes(2);
  });

  it("붙여넣기에서 취소하면 저장하지 않고 창과 넣은 글이 남는다", async () => {
    await show();
    await choose("글 붙여넣기");
    await userEvent.paste(SKILL_MD);
    m.importText.mockResolvedValueOnce(result({ status: "exists", row: undefined, text: SKILL_MD }));
    await userEvent.click(within(screen.getByRole("dialog", { name: "글 붙여넣기" })).getByRole("button", { name: "가져오기" }));
    await userEvent.click(within(screen.getByRole("dialog", { name: "같은 이름의 스킬이 있습니다" })).getByRole("button", { name: "취소" }));
    expect(m.importText).toHaveBeenCalledTimes(1);
    expect(screen.getByRole("dialog", { name: "글 붙여넣기" })).toBeInTheDocument();
    expect(screen.getByLabelText("SKILL.md 내용")).toHaveValue(SKILL_MD);
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
  });
});
