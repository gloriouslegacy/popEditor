// T15.4(화면: 목록·검색·삭제 확인)·T15.11(화면: 기본 스킬 두 언어 제목·설명) · 켜기·내보내기·빈 화면·키보드.
import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { skills } from "../../../ipc";
import styles from "./Skills.module.css";

const m = vi.hoisted(() => ({ list: vi.fn(), remove: vi.fn(), setEnabled: vi.fn(), export: vi.fn() }));
vi.mock("../../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../../ipc")>()),
  skills: m,
}));

const row = (name: string, over: Partial<skills.SkillRow> = {}): skills.SkillRow => ({
  name,
  title: name,
  description: "",
  when: "manual",
  where: ["generate", "edit"],
  enabled: true,
  builtin: false,
  bodyBytes: 1,
  ...over,
});
const builtin = (name: string, key: string) =>
  row(name, { builtin: true, title: "", titleKey: `L_SKILL_BUILTIN_${key}_TITLE`, descriptionKey: `L_SKILL_BUILTIN_${key}_DESC` });
const BUILTINS = [
  builtin("copy-polish", "COPY_POLISH"),
  builtin("sale-copy", "SALE_COPY"),
  builtin("event-notice", "EVENT_NOTICE"),
  builtin("english-polish", "ENGLISH_POLISH"),
];
const MINE = row("brand-tone", { title: "우리 매장 말투", description: "매장 말투를 지킵니다.", when: "auto", where: ["generate"] });
const ALL = [...BUILTINS, MINE];

function later<T>() {
  let resolve!: (v: T) => void;
  const promise = new Promise<T>((r) => (resolve = r));
  return { promise, resolve };
}

/** 저장소·문구는 모듈 단위 상태라 시험마다 새로 불러온다. `language` 는 그리기 전에 정한다. */
async function show(rows: skills.SkillRow[] | Promise<skills.SkillRow[]> = ALL, language: "ko" | "en" = "ko") {
  vi.resetModules();
  const { SkillsSection } = await import("./SkillsSection");
  const { setLanguage } = await import("../../../ui/messages");
  const { AppError } = await import("../../../ipc");
  setLanguage(language);
  m.list.mockReturnValueOnce(rows instanceof Promise ? rows : Promise.resolve(rows));
  await act(async () => {
    render(<SkillsSection />);
  });
  return { fail: (code: string) => new AppError(code, `x ${code}`) };
}

const line = (name: string) => within(screen.getByTestId(`skill_${name}`));
const titles = () => screen.queryAllByTestId(/^skill_/).map((li) => li.querySelector("b")?.textContent);
/** 묶음마다 [제목, 개수 글, 줄 수]. */
const groups = () =>
  screen.queryAllByRole("list").map((ul) => {
    const head = document.getElementById(ul.getAttribute("aria-labelledby") ?? "")!;
    return [head.textContent, head.nextElementSibling?.textContent, within(ul).getAllByRole("listitem").length];
  });
const openMenu = async (title: string) => userEvent.click(screen.getByRole("button", { name: `${title} 더 보기` }));

beforeEach(() => Object.values(m).forEach((f) => f.mockReset()));

describe("목록(T15.11 화면·F15 목록 줄)", () => {
  it("묶음 기본 스킬 4종 → 내 스킬(T21.2: 제목 + 개수), 줄은 제목·설명 한 줄·쓰는 때·켜기·더 보기만", async () => {
    await show();
    expect(m.list).toHaveBeenCalledTimes(1);
    expect(titles()).toEqual(["카피 다듬기", "세일/할인 문구", "행사 안내문", "영어 문구 다듬기", "우리 매장 말투"]);
    expect(groups()).toEqual([
      ["기본 스킬", "4개", 4],
      ["내 스킬", "1개", 1],
    ]);
    expect(screen.getByRole("heading", { name: "기본 스킬" }).tagName).toBe("H4");
    const sale = screen.getByTestId("skill_sale-copy");
    expect(sale.querySelector("small")).toHaveTextContent("할인율·기간·조건이 한눈에 보이는 세일 문구를 씁니다.");
    expect(within(sale).queryByText("sale-copy")).not.toBeInTheDocument();
    expect(sale).not.toHaveTextContent("쓰는 곳");
    expect(line("sale-copy").getByText("부를 때만")).toBeInTheDocument();
    expect(line("sale-copy").getByRole("switch", { name: "세일/할인 문구 켜기" })).toHaveAttribute("aria-checked", "true");
    expect(line("brand-tone").getByText("스스로 쓰기")).toBeInTheDocument();
  });

  it("위 줄 단추는 가져오기(메뉴) → 새 스킬, 주 버튼은 새 스킬 하나(T21.2)", async () => {
    await show();
    const section = screen.getByTestId("skillsSection");
    const buttons = within(section).getAllByRole("button").slice(0, 2);
    expect(buttons.map((b) => b.textContent)).toEqual(["가져오기", "새 스킬"]);
    expect(buttons[0]).toHaveAttribute("aria-haspopup", "menu");
    expect([...section.querySelectorAll(`.${styles.pri}`)]).toEqual([buttons[1]]);
  });

  it("English 화면이면 기본 스킬 제목·설명·묶음이 영어, 한글 없음", async () => {
    await show(BUILTINS, "en");
    expect(titles()).toEqual(["Polish copy", "Sale copy", "Event notice", "Polish English copy"]);
    expect(groups()).toEqual([["Built-in skills", "4", 4]]);
    const text = screen.getByTestId("skillsSection").textContent ?? "";
    expect(text).not.toMatch(/[가-힣]/);
  });

  it("불러오는 중 → 안내, 받으면 목록", async () => {
    const pending = later<skills.SkillRow[]>();
    await show(pending.promise);
    expect(screen.getByRole("status")).toHaveTextContent("스킬 목록을 불러오고 있습니다.");
    expect(screen.queryByRole("list")).not.toBeInTheDocument();
    await act(async () => pending.resolve(ALL));
    expect(screen.getAllByRole("list")).toHaveLength(2);
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
  });

  it("읽기 실패 → 불러오는 중 대신 오류", async () => {
    const pending = later<skills.SkillRow[]>();
    const { fail } = await show(pending.promise);
    // 받은 약속을 거부된 약속으로 풀면 skills.list 가 실패한 것과 같다.
    await act(async () => pending.resolve(Promise.reject(fail("E_FILE_BROKEN")) as never));
    expect(screen.getByRole("alert")).toHaveTextContent("E_FILE_BROKEN");
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
  });

  it("목록 0 → 빈 화면 안내", async () => {
    await show([]);
    expect(screen.queryByRole("list")).not.toBeInTheDocument();
    expect(screen.getByText("스킬이 없습니다.")).toBeInTheDocument();
  });
});

describe("찾기(T15.4)", () => {
  it("제목·이름·설명으로 거르고, 0건이면 안내, 지우면 전부", async () => {
    await show();
    const search = screen.getByLabelText("찾기");
    expect(search).toHaveAttribute("placeholder", "제목, 이름, 설명");
    await userEvent.type(search, "  세일 ");
    expect(titles()).toEqual(["세일/할인 문구"]);
    expect(groups()).toEqual([["기본 스킬", "1개", 1]]);
    await userEvent.clear(search);
    await userEvent.type(search, "BRAND");
    expect(titles()).toEqual(["우리 매장 말투"]);
    expect(groups()).toEqual([["내 스킬", "1개", 1]]);
    await userEvent.clear(search);
    await userEvent.type(search, "말투를 지킵");
    expect(titles()).toEqual(["우리 매장 말투"]);
    await userEvent.clear(search);
    await userEvent.type(search, "없는 스킬");
    expect(screen.queryByRole("list")).not.toBeInTheDocument();
    expect(screen.getByText("찾는 스킬이 없습니다.")).toBeInTheDocument();
    await userEvent.clear(search);
    expect(titles()).toHaveLength(5);
  });

  it("0건이면 `검색어 지우기`: 누르면 칸을 비우고 전부 보이며 포커스는 찾기 칸(T21.2)", async () => {
    await show();
    const search = screen.getByLabelText("찾기");
    await userEvent.type(search, "없는 스킬");
    expect(screen.queryAllByRole("heading")).toHaveLength(0);
    await userEvent.click(screen.getByRole("button", { name: "검색어 지우기" }));
    expect(search).toHaveValue("");
    expect(search).toHaveFocus();
    expect(titles()).toHaveLength(5);
    expect(screen.queryByRole("button", { name: "검색어 지우기" })).not.toBeInTheDocument();
  });
});

describe("켜기 스위치", () => {
  it("기본 스킬도 끄고 켠다, 실패하면 저장된 값으로 되돌리고 오류", async () => {
    const { fail } = await show();
    m.setEnabled.mockResolvedValueOnce({ ...BUILTINS[1], enabled: false });
    const sw = screen.getByRole("switch", { name: "세일/할인 문구 켜기" });
    await userEvent.click(sw);
    expect(m.setEnabled).toHaveBeenCalledWith("sale-copy", false);
    expect(sw).toHaveAttribute("aria-checked", "false");

    m.setEnabled.mockRejectedValueOnce(fail("E_SAVE"));
    await userEvent.click(screen.getByRole("switch", { name: "우리 매장 말투 켜기" }));
    expect(screen.getByRole("switch", { name: "우리 매장 말투 켜기" })).toHaveAttribute("aria-checked", "true");
    expect(screen.getByRole("alert")).toHaveTextContent("E_SAVE");
  });

  it("바꾸는 중에는 다른 스위치·메뉴를 막는다(포커스는 유지)", async () => {
    await show();
    const pending = later<skills.SkillRow | null>();
    m.setEnabled.mockReturnValueOnce(pending.promise);
    await userEvent.click(screen.getByRole("switch", { name: "카피 다듬기 켜기" }));
    const other = screen.getByRole("switch", { name: "행사 안내문 켜기" });
    expect(other).toHaveAttribute("aria-disabled", "true");
    await userEvent.click(other);
    await openMenu("행사 안내문");
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    expect(m.setEnabled).toHaveBeenCalledTimes(1);
    await act(async () => pending.resolve(null));
  });
});

describe("더 보기 메뉴·삭제(T15.4)", () => {
  it("기본 스킬은 복제·내보내기(편집·삭제 없음), 내 스킬은 편집·복제·내보내기·삭제", async () => {
    await show();
    await openMenu("카피 다듬기");
    expect(within(screen.getByRole("menu")).getAllByRole("menuitem").map((b) => b.textContent)).toEqual(["복제", "내보내기"]);
    await userEvent.keyboard("{Escape}");
    await openMenu("우리 매장 말투");
    expect(within(screen.getByRole("menu")).getAllByRole("menuitem").map((b) => b.textContent)).toEqual([
      "편집",
      "복제",
      "내보내기",
      "삭제",
    ]);
  });

  it("삭제는 확인 뒤: 취소면 부르지 않고, 삭제면 지우고 안내", async () => {
    await show();
    await openMenu("우리 매장 말투");
    await userEvent.click(screen.getByRole("menuitem", { name: "삭제" }));
    const dialog = screen.getByRole("dialog", { name: "스킬 삭제" });
    expect(dialog).toHaveTextContent("우리 매장 말투 스킬을 지울까요?");
    await userEvent.click(within(dialog).getByRole("button", { name: "취소" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(m.remove).not.toHaveBeenCalled();

    m.remove.mockResolvedValueOnce(null);
    m.list.mockResolvedValueOnce(BUILTINS);
    await openMenu("우리 매장 말투");
    await userEvent.click(screen.getByRole("menuitem", { name: "삭제" }));
    await userEvent.click(within(screen.getByRole("dialog")).getByRole("button", { name: "삭제" }));
    expect(m.remove).toHaveBeenCalledWith("brand-tone");
    expect(screen.getByRole("status")).toHaveTextContent("우리 매장 말투 스킬을 지웠습니다.");
    expect(titles()).toHaveLength(4);
    expect(screen.getByLabelText("찾기")).toHaveFocus();
  });

  it("삭제 실패면 목록 그대로·오류", async () => {
    const { fail } = await show();
    m.remove.mockRejectedValueOnce(fail("E_SAVE"));
    await openMenu("우리 매장 말투");
    await userEvent.click(screen.getByRole("menuitem", { name: "삭제" }));
    await userEvent.click(within(screen.getByRole("dialog")).getByRole("button", { name: "삭제" }));
    expect(screen.getByRole("alert")).toHaveTextContent("E_SAVE");
    expect(screen.getByRole("alert").querySelector("svg")).not.toBeNull();
    expect(titles()).toHaveLength(5);
    expect(screen.getByRole("button", { name: "우리 매장 말투 더 보기" })).toHaveFocus();
  });

  it("확인창 Esc 는 확인창만 닫는다(설정 창으로 넘기지 않음)", async () => {
    await show();
    const onDoc = vi.fn();
    document.addEventListener("keydown", onDoc);
    await openMenu("우리 매장 말투");
    await userEvent.click(screen.getByRole("menuitem", { name: "삭제" }));
    await userEvent.keyboard("{Escape}");
    document.removeEventListener("keydown", onDoc);
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(onDoc).not.toHaveBeenCalled();
    expect(m.remove).not.toHaveBeenCalled();
  });
});

describe("메뉴 키보드", () => {
  it("Enter 로 열면 첫 항목, ↓↑ 로 돌고, Esc 는 메뉴만 닫고 단추로 돌아간다", async () => {
    await show();
    const more = screen.getByRole("button", { name: "우리 매장 말투 더 보기" });
    act(() => more.focus());
    await userEvent.keyboard("{Enter}");
    expect(more).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByRole("menuitem", { name: "편집" })).toHaveFocus();
    await userEvent.keyboard("{ArrowDown}");
    expect(screen.getByRole("menuitem", { name: "복제" })).toHaveFocus();
    await userEvent.keyboard("{ArrowUp}");
    expect(screen.getByRole("menuitem", { name: "편집" })).toHaveFocus();
    await userEvent.keyboard("{ArrowUp}");
    expect(screen.getByRole("menuitem", { name: "삭제" })).toHaveFocus();
    await userEvent.keyboard("{ArrowDown}");
    expect(screen.getByRole("menuitem", { name: "편집" })).toHaveFocus();

    const onDoc = vi.fn();
    document.addEventListener("keydown", onDoc);
    await userEvent.keyboard("{Escape}");
    document.removeEventListener("keydown", onDoc);
    expect(onDoc).not.toHaveBeenCalled();
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    expect(more).toHaveFocus();
  });

  it("바깥을 누르면 닫힌다", async () => {
    await show();
    await openMenu("카피 다듬기");
    await userEvent.click(screen.getByLabelText("찾기"));
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
  });
});

describe("내보내기", () => {
  it("화면 언어로 부르고, 저장하면 파일 이름 안내, 취소(null)면 아무것도 안 함", async () => {
    await show();
    m.export.mockResolvedValueOnce({ status: "saved", file: "sale-copy.zip" });
    await openMenu("세일/할인 문구");
    await userEvent.click(screen.getByRole("menuitem", { name: "내보내기" }));
    expect(m.export).toHaveBeenCalledWith("sale-copy", "ko");
    expect(await screen.findByRole("status")).toHaveTextContent("세일/할인 문구 스킬을 sale-copy.zip 파일로 내보냈습니다.");

    m.export.mockResolvedValueOnce(null);
    await openMenu("우리 매장 말투");
    await userEvent.click(screen.getByRole("menuitem", { name: "내보내기" }));
    expect(m.export).toHaveBeenLastCalledWith("brand-tone", "ko");
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("English 화면이면 en 으로 부른다, 실패면 오류", async () => {
    const { fail } = await show(ALL, "en");
    m.export.mockRejectedValueOnce(fail("E_SAVE"));
    await userEvent.click(screen.getByRole("button", { name: "More for Polish copy" }));
    await userEvent.click(screen.getByRole("menuitem", { name: "Export" }));
    expect(m.export).toHaveBeenCalledWith("copy-polish", "en");
    expect(await screen.findByRole("alert")).toHaveTextContent("E_SAVE");
  });
});
