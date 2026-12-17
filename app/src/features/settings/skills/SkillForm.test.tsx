// T15.4(화면: 새로 만들기·편집·이름 바꾸기·복제 이름) · T15.13(화면: 폼 경계값·칸 옆 오류) · T15.14(E_SAVE 입력 보존) · 같은 이름 확인 · 키보드.
import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { skills } from "../../../ipc";

const m = vi.hoisted(() => ({
  list: vi.fn(),
  get: vi.fn(),
  save: vi.fn(),
  remove: vi.fn(),
  setEnabled: vi.fn(),
  export: vi.fn(),
}));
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
const SALE = row("sale-copy", {
  builtin: true,
  title: "",
  titleKey: "L_SKILL_BUILTIN_SALE_COPY_TITLE",
  descriptionKey: "L_SKILL_BUILTIN_SALE_COPY_DESC",
});
const MINE = row("brand-tone", { title: "우리 매장 말투", description: "매장 말투를 지킵니다.", when: "auto", where: ["generate"] });
const ALL = [SALE, MINE];
const doc = (r: skills.SkillRow, body = "# 본문\n- 짧게"): skills.SkillDoc => ({ ...r, body });

function later<T>() {
  let resolve!: (v: T) => void;
  const promise = new Promise<T>((r) => (resolve = r));
  return { promise, resolve };
}

/** 저장소·문구는 모듈 단위 상태라 시험마다 새로 불러온다. */
async function show(rows: skills.SkillRow[] = ALL, language: "ko" | "en" = "ko") {
  vi.resetModules();
  const { SkillsSection } = await import("./SkillsSection");
  const { setLanguage } = await import("../../../ui/messages");
  const { AppError } = await import("../../../ipc");
  setLanguage(language);
  m.list.mockResolvedValueOnce(rows);
  await act(async () => {
    render(<SkillsSection />);
  });
  return { fail: (code: string, params: Record<string, string> = {}) => new AppError(code, `x ${code}`, params) };
}

const form = () => within(screen.getByTestId("skillForm"));
const field = (label: string) => form().getByLabelText(label);
const fill = async (label: string, text: string) => {
  await userEvent.clear(field(label));
  if (text) {
    await userEvent.click(field(label));
    await userEvent.paste(text);
  }
};
const saveBtn = () => form().getByRole("button", { name: "저장" });
const openNew = async () => userEvent.click(screen.getByRole("button", { name: "새 스킬" }));
const openFrom = async (title: string, item: string) => {
  await userEvent.click(screen.getByRole("button", { name: `${title} 더 보기` }));
  await userEvent.click(screen.getByRole("menuitem", { name: item }));
};
const fillNew = async () => {
  await fill("이름", "menu-board");
  await fill("제목", "  메뉴판 문구 ");
  await fill("설명", "메뉴 이름과 가격을 맞춥니다.");
  await fill("본문", "- 가격은 오른쪽");
};
const errorOf = (el: HTMLElement) => document.getElementById(el.getAttribute("aria-describedby")?.split(" ").pop() ?? "");

beforeEach(() => Object.values(m).forEach((f) => f.mockReset()));

describe("새로 만들기(T15.4)", () => {
  it("소개 줄 옆 단추로 열고, 첫 칸에 포커스, 기본값은 부를 때만·쓰는 곳 둘 다", async () => {
    await show();
    await openNew();
    expect(screen.getByRole("dialog", { name: "새 스킬" })).toBeInTheDocument();
    expect(field("이름")).toHaveFocus();
    expect(field("이름")).toHaveValue("");
    expect(field("이름")).toHaveAccessibleDescription("영문 소문자, 숫자, -만 씁니다.폴더 이름이 됩니다.");
    expect(form().getByRole("radio", { name: "부를 때만" })).toBeChecked();
    expect(form().getByRole("checkbox", { name: "시안 생성" })).toBeChecked();
    expect(form().getByRole("checkbox", { name: "대화 수정" })).toBeChecked();
  });

  it("저장: 앞뒤 공백만 빼고 보내고, saved 면 닫고 목록·안내, 포커스는 새로 만들기로", async () => {
    await show();
    await openNew();
    await fillNew();
    await userEvent.click(form().getByRole("radio", { name: "스스로 쓰기" }));
    await userEvent.click(form().getByRole("checkbox", { name: "대화 수정" }));
    const saved = row("menu-board", { title: "메뉴판 문구" });
    m.save.mockResolvedValueOnce({ status: "saved", row: saved });
    m.list.mockResolvedValueOnce([...ALL, saved]);
    await userEvent.click(saveBtn());
    expect(m.save).toHaveBeenCalledWith({
      original: null,
      name: "menu-board",
      title: "메뉴판 문구",
      description: "메뉴 이름과 가격을 맞춥니다.",
      body: "- 가격은 오른쪽",
      when: "auto",
      where: ["generate"],
      overwrite: false,
    });
    expect(screen.queryByTestId("skillForm")).not.toBeInTheDocument();
    expect(screen.getByRole("status")).toHaveTextContent("메뉴판 문구 스킬을 저장했습니다.");
    expect(screen.getByTestId("skill_menu-board")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "새 스킬" })).toHaveFocus();
  });

  it("저장 중에는 단추가 잠기고 다시 눌러도 한 번만 보낸다", async () => {
    await show();
    await openNew();
    await fillNew();
    const pending = later<skills.SaveOutcome>();
    m.save.mockReturnValueOnce(pending.promise);
    await userEvent.click(saveBtn());
    const busy = form().getByRole("button", { name: "저장하는 중…" });
    expect(busy).toHaveAttribute("aria-disabled", "true");
    await userEvent.click(busy);
    expect(m.save).toHaveBeenCalledTimes(1);
    m.list.mockResolvedValueOnce(ALL);
    await act(async () => pending.resolve({ status: "saved", row: row("menu-board") }));
    expect(screen.queryByTestId("skillForm")).not.toBeInTheDocument();
  });
});

describe("칸 옆 오류(T15.13 화면)", () => {
  it("사전 검사에 걸리면 백엔드를 부르지 않고 그 칸에 오류·aria-invalid·포커스", async () => {
    await show();
    await openNew();
    await fillNew();
    await fill("이름", "Menu_Board");
    await userEvent.click(saveBtn());
    expect(m.save).not.toHaveBeenCalled();
    expect(field("이름")).toHaveAttribute("aria-invalid", "true");
    expect(field("이름")).toHaveFocus();
    expect(errorOf(field("이름"))).toHaveTextContent("E_FORMAT: 이름 형식이 올바르지 않습니다 (영문 소문자·숫자");
    expect(field("제목")).toHaveAttribute("aria-invalid", "false");
  });

  it("기본 스킬 이름은 이름 칸에 E_DUP_NAME", async () => {
    await show();
    await openNew();
    await fillNew();
    await fill("이름", "sale-copy");
    await userEvent.click(saveBtn());
    expect(m.save).not.toHaveBeenCalled();
    expect(errorOf(field("이름"))).toHaveTextContent("E_DUP_NAME");
  });

  it("제목 60자는 보내고 61자는 제목 칸 E_RANGE", async () => {
    await show();
    await openNew();
    await fillNew();
    await fill("제목", "가".repeat(61));
    await userEvent.click(saveBtn());
    expect(m.save).not.toHaveBeenCalled();
    expect(errorOf(field("제목"))).toHaveTextContent("E_RANGE: 제목은(는) 1~60 사이여야 합니다");
    await fill("제목", "가".repeat(60));
    m.save.mockResolvedValueOnce({ status: "saved", row: row("menu-board") });
    m.list.mockResolvedValueOnce(ALL);
    await userEvent.click(saveBtn());
    expect(m.save).toHaveBeenCalledTimes(1);
  });

  it("쓰는 곳을 다 끄면 쓰는 곳 묶음에 오류", async () => {
    await show();
    await openNew();
    await fillNew();
    await userEvent.click(form().getByRole("checkbox", { name: "시안 생성" }));
    await userEvent.click(form().getByRole("checkbox", { name: "대화 수정" }));
    await userEvent.click(saveBtn());
    const gen = form().getByRole("checkbox", { name: "시안 생성" });
    expect(gen).toHaveAttribute("aria-invalid", "true");
    expect(gen).toHaveFocus();
    expect(errorOf(gen)).toHaveTextContent("E_RANGE: 쓰는 곳은(는) 1~2 사이여야 합니다");
  });

  it("백엔드 오류: field 가 있으면 그 칸, 없으면 폼 아래 상자", async () => {
    const { fail } = await show();
    await openNew();
    await fillNew();
    m.save.mockRejectedValueOnce(fail("E_RANGE", { field: "body", min: "1", max: "65536" }));
    await userEvent.click(saveBtn());
    expect(errorOf(field("본문"))).toHaveTextContent("E_RANGE: 본문은(는) 1~65536 사이여야 합니다");
    expect(form().queryByRole("alert")).not.toBeInTheDocument();

    m.save.mockRejectedValueOnce(fail("E_TOO_MANY", { field: "skills", n: "200" }));
    await userEvent.click(saveBtn());
    expect(field("본문")).toHaveAttribute("aria-invalid", "false");
    expect(form().getByRole("alert")).toHaveTextContent("E_TOO_MANY: 스킬은(는) 최대 200개입니다");
  });
});

describe("E_SAVE(T15.14)", () => {
  it("저장 실패면 폼과 넣은 값을 그대로 두고 오류, 목록은 실제 상태로 다시 읽는다", async () => {
    const { fail } = await show();
    await openNew();
    await fillNew();
    m.save.mockRejectedValueOnce(fail("E_SAVE", { path: "skills" }));
    m.list.mockResolvedValueOnce(ALL);
    await userEvent.click(saveBtn());
    expect(form().getByRole("alert")).toHaveTextContent("E_SAVE");
    expect(field("이름")).toHaveValue("menu-board");
    expect(field("본문")).toHaveValue("- 가격은 오른쪽");
    expect(m.list).toHaveBeenCalledTimes(2);
    expect(screen.queryByTestId("skill_menu-board")).not.toBeInTheDocument();
    expect(saveBtn()).toHaveAttribute("aria-disabled", "false");
  });
});

describe("같은 이름(F15 예외)", () => {
  it("exists 면 확인: 취소는 폼을 두고, 덮어쓰기는 overwrite 로 다시 보낸다", async () => {
    await show();
    await openNew();
    await fillNew();
    m.save.mockResolvedValue({ status: "exists" });
    await userEvent.click(saveBtn());
    const ask = screen.getByRole("dialog", { name: "같은 이름의 스킬이 있습니다" });
    expect(ask).toHaveTextContent("menu-board");
    await userEvent.click(within(ask).getByRole("button", { name: "취소" }));
    expect(screen.queryByTestId("skillSameName")).not.toBeInTheDocument();
    expect(field("이름")).toHaveValue("menu-board");

    await userEvent.click(saveBtn());
    m.save.mockReset();
    m.save.mockResolvedValueOnce({ status: "saved", row: row("menu-board") });
    m.list.mockResolvedValueOnce(ALL);
    await userEvent.click(screen.getByRole("button", { name: "덮어쓰기" }));
    expect(m.save).toHaveBeenCalledWith(expect.objectContaining({ name: "menu-board", overwrite: true }));
    expect(screen.queryByTestId("skillForm")).not.toBeInTheDocument();
  });

  it("확인창 Esc 는 확인창만 닫는다", async () => {
    await show();
    await openNew();
    await fillNew();
    m.save.mockResolvedValueOnce({ status: "exists" });
    await userEvent.click(saveBtn());
    await userEvent.keyboard("{Escape}");
    expect(screen.queryByTestId("skillSameName")).not.toBeInTheDocument();
    expect(screen.getByTestId("skillForm")).toBeInTheDocument();
  });
});

describe("편집·복제(T15.4)", () => {
  it("편집은 내 스킬만, 값을 채워 열고 이름을 바꾸면 original 로 보낸다, 포커스는 찾기 칸으로", async () => {
    await show();
    m.get.mockResolvedValueOnce(doc(MINE));
    await openFrom("우리 매장 말투", "편집");
    expect(m.get).toHaveBeenCalledWith("brand-tone");
    expect(screen.getByRole("dialog", { name: "스킬 편집" })).toBeInTheDocument();
    expect(field("이름")).toHaveValue("brand-tone");
    expect(field("제목")).toHaveValue("우리 매장 말투");
    expect(field("설명")).toHaveValue("매장 말투를 지킵니다.");
    expect(field("본문")).toHaveValue("# 본문\n- 짧게");
    expect(form().getByRole("radio", { name: "스스로 쓰기" })).toBeChecked();
    expect(form().getByRole("checkbox", { name: "대화 수정" })).not.toBeChecked();

    await fill("이름", "brand-voice");
    const renamed = row("brand-voice", { title: "우리 매장 말투" });
    m.save.mockResolvedValueOnce({ status: "saved", row: renamed });
    m.list.mockResolvedValueOnce([SALE, renamed]);
    await userEvent.click(saveBtn());
    expect(m.save).toHaveBeenCalledWith(expect.objectContaining({ original: "brand-tone", name: "brand-voice", overwrite: false }));
    expect(screen.queryByTestId("skill_brand-tone")).not.toBeInTheDocument();
    expect(screen.getByLabelText("찾기")).toHaveFocus();
  });

  it("기본 스킬 복제: 화면 언어 제목, 이름은 -copy(겹치면 -copy-2), original 없음", async () => {
    await show([SALE, MINE, row("sale-copy-copy")]);
    m.get.mockResolvedValueOnce(doc(SALE));
    await openFrom("세일/할인 문구", "복제");
    expect(screen.getByRole("dialog", { name: "스킬 복제" })).toBeInTheDocument();
    expect(field("이름")).toHaveValue("sale-copy-copy-2");
    expect(field("제목")).toHaveValue("세일/할인 문구");
    expect(field("설명")).toHaveValue("할인율·기간·조건이 한눈에 보이는 세일 문구를 씁니다.");
    m.save.mockResolvedValueOnce({ status: "saved", row: row("sale-copy-copy-2") });
    m.list.mockResolvedValueOnce(ALL);
    await userEvent.click(saveBtn());
    expect(m.save).toHaveBeenCalledWith(expect.objectContaining({ original: null, name: "sale-copy-copy-2" }));
  });

  it("본문 받기 실패면 폼을 열지 않고 절에 오류", async () => {
    const { fail } = await show();
    m.get.mockRejectedValueOnce(fail("E_FILE_BROKEN"));
    await openFrom("우리 매장 말투", "편집");
    expect(screen.queryByTestId("skillForm")).not.toBeInTheDocument();
    expect(screen.getByRole("alert")).toHaveTextContent("E_FILE_BROKEN");
  });
});

describe("닫기·키보드", () => {
  it("Esc·취소는 폼만 닫고(설정 창으로 넘기지 않음) 연 단추로 돌아간다", async () => {
    await show();
    const onDoc = vi.fn();
    document.addEventListener("keydown", onDoc);
    await openNew();
    await fill("제목", "바뀐 값");
    await userEvent.keyboard("{Escape}");
    document.removeEventListener("keydown", onDoc);
    expect(onDoc).not.toHaveBeenCalledWith(expect.objectContaining({ key: "Escape" }));
    expect(screen.queryByTestId("skillForm")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "새 스킬" })).toHaveFocus();

    await openNew();
    await userEvent.click(form().getByRole("button", { name: "취소" }));
    expect(screen.queryByTestId("skillForm")).not.toBeInTheDocument();
    expect(m.save).not.toHaveBeenCalled();
  });

  it("Tab 은 폼 안에서 돈다(본문 칸 포함)", async () => {
    await show();
    await openNew();
    act(() => saveBtn().focus());
    await userEvent.tab();
    expect(field("이름")).toHaveFocus();
    await userEvent.tab({ shift: true });
    expect(saveBtn()).toHaveFocus();
    act(() => field("본문").focus());
    await userEvent.tab();
    expect(form().getByRole("radio", { name: "부를 때만" })).toHaveFocus();
  });

  it("English 화면이면 폼 글이 영어, 한글 없음", async () => {
    await show(ALL, "en");
    await userEvent.click(screen.getByRole("button", { name: "New skill" }));
    const dialog = screen.getByRole("dialog", { name: "New skill" });
    expect(dialog.textContent).not.toMatch(/[가-힣]/);
  });
});
