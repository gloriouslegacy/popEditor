import { useState } from "react";
import { beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { makeOverview } from "../../ipc/overview.testkit";

// 저장소는 모듈 단위 상태라 resetModules 로 새로 불러온다. 그때도 같은 모의 함수를 쓰도록 hoisted.
const m = vi.hoisted(() => ({
  app: { version: vi.fn() },
  update: { check: vi.fn(), install: vi.fn() },
  settings: { get: vi.fn(), recheck: vi.fn(), setGeneral: vi.fn(), openLink: vi.fn() },
  skills: { list: vi.fn() },
}));
vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  ...m,
}));

type Section = "ai" | "skills" | "general" | "about";

beforeEach(() => {
  m.settings.get.mockReset().mockResolvedValue(makeOverview());
  m.settings.recheck.mockReset();
  m.app.version.mockReset().mockResolvedValue("0.0.1");
  m.update.check.mockReset().mockResolvedValue({ status: "none" });
  m.skills.list.mockReset().mockResolvedValue([]);
});

type ShowOptions = { section?: Section; focus?: "usage"; usage?: boolean; loaded?: boolean };

/** 창을 연 버튼과 함께 그린다. loaded=false 면 상태를 받기 전(확인 중)에 머문다. usage 면 사용량 묶음이 그려지게 조회를 켠다. */
async function show({ section, focus, usage = false, loaded = true }: ShowOptions = {}) {
  vi.resetModules();
  const { SettingsWindow, loadAiOverview } = await import("./index");
  const { AppError } = await import("../../ipc");
  if (usage) {
    const { startUsage, stopUsage } = await import("./usage/usageStore");
    startUsage();
    onTestFinished(stopUsage);
  }
  if (!loaded) m.settings.get.mockReturnValueOnce(new Promise(() => {}));
  const onClose = vi.fn();
  function Host() {
    const [open, setOpen] = useState(false);
    return (
      <>
        <button onClick={() => setOpen(true)}>열기</button>
        <SettingsWindow
          open={open}
          section={section}
          focus={focus}
          onUpdateFound={vi.fn()}
          onClose={() => {
            onClose();
            setOpen(false);
          }}
        />
      </>
    );
  }
  render(<Host />);
  await act(async () => {
    if (loaded) await loadAiOverview();
    else void loadAiOverview();
  });
  const opener = screen.getByRole("button", { name: "열기" });
  await userEvent.click(opener);
  return { AppError, onClose, opener };
}

const win = () => within(screen.getByTestId("settings"));
const tab = (name: string) => win().getByRole("button", { name });
/** 지금 절: 목록의 현재 표시·본문 제목·본문이 함께 바뀐다. */
function expectSection(name: string, testId: string) {
  expect(win().getByRole("button", { current: "page" })).toHaveTextContent(name);
  expect(win().getByRole("heading", { level: 3 })).toHaveTextContent(name);
  expect(screen.getByTestId(testId)).toBeInTheDocument();
}

describe("SettingsWindow 틀", () => {
  it("제목·닫기·절 목록 AI·스킬·일반·정보, 기본 절은 AI, 확인 중에도 닫기는 켜짐(T12.11·F15)", async () => {
    await show({ loaded: false });
    expect(screen.getByRole("dialog", { name: "설정" })).toBe(screen.getByTestId("settings"));
    expect(win().getByRole("navigation", { name: "설정 절" })).toBeInTheDocument();
    expect(within(win().getByRole("navigation")).getAllByRole("button").map((b) => b.textContent)).toEqual(["AI", "스킬", "일반", "정보"]);
    expectSection("AI", "aiSection");
    expect(win().getByRole("status")).toHaveTextContent("확인 중");
    expect(win().getByRole("button", { name: "닫기" })).toBeEnabled();
  });

  it.each(["닫기", "Esc"])("열면 포커스가 창 안으로, %s 로 닫으면 연 버튼으로", async (how) => {
    const { opener } = await show();
    expect(screen.getByTestId("settings")).toContainElement(document.activeElement as HTMLElement);
    if (how === "Esc") await userEvent.keyboard("{Escape}");
    else await userEvent.click(screen.getByTestId("close"));
    expect(screen.queryByTestId("settings")).not.toBeInTheDocument();
    expect(opener).toHaveFocus();
  });

  it("닫기 버튼·Esc → onClose, open=false 면 그리지 않는다", async () => {
    const { onClose, opener } = await show();
    await userEvent.click(screen.getByTestId("close"));
    await userEvent.click(opener);
    await userEvent.keyboard("{Escape}");
    expect(onClose).toHaveBeenCalledTimes(2);

    const { SettingsWindow } = await import("./index");
    const { container } = render(<SettingsWindow open={false} onClose={onClose} onUpdateFound={vi.fn()} />);
    expect(container).toBeEmptyDOMElement();
  });

  it("Tab·Shift+Tab 은 창 안에서만 돈다(비활성 요소 제외)", async () => {
    await show();
    const dialog = screen.getByTestId("settings");
    const first = screen.getByTestId("close");
    // `다시 확인` 이 AI 절 맨 위로 옮겨져 끝 요소는 절 맨 아래 컨트롤이다.
    const last = [...dialog.querySelectorAll<HTMLElement>("button:enabled, select:enabled, input:enabled")].at(-1);

    expect(dialog).toHaveFocus();
    await userEvent.tab({ shift: true });
    expect(last).toHaveFocus();
    await userEvent.tab();
    expect(first).toHaveFocus();
    await userEvent.tab({ shift: true });
    expect(last).toHaveFocus();

    act(() => dialog.focus());
    await userEvent.tab();
    expect(first).toHaveFocus();
    // 가운데에서는 다음 요소로 그대로 간다.
    await userEvent.tab();
    expect(tab("AI")).toHaveFocus();

    // 누른 버튼이 비활성이 되어 포커스가 창 밖으로 빠져도 Tab 이면 돌아온다.
    act(() => (document.activeElement as HTMLElement).blur());
    await userEvent.tab();
    expect(first).toHaveFocus();
  });

  it("오류 뒤 닫았다 다시 열면 지난 오류가 보이지 않는다", async () => {
    const { AppError, opener } = await show();
    m.settings.recheck.mockRejectedValueOnce(new AppError("E_SAVE", "settings_recheck E_SAVE", { path: "settings.json" }));
    await userEvent.click(screen.getByTestId("recheck"));
    expect(win().getByRole("alert")).toHaveTextContent("E_SAVE");

    await userEvent.click(screen.getByTestId("close"));
    expect(screen.queryByTestId("settings")).not.toBeInTheDocument();
    await userEvent.click(opener);
    expect(screen.getByTestId("settings")).toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });
});

describe("사용량 묶음으로 열기(T26.3)", () => {
  const spyScroll = () => {
    const scroll = vi.spyOn(Element.prototype, "scrollIntoView");
    onTestFinished(() => scroll.mockRestore());
    return scroll;
  };

  it("focus=usage 면 AI 절 사용량 묶음 제목을 보이게 스크롤하고 포커스, 닫으면 연 버튼으로", async () => {
    const scroll = spyScroll();
    const { opener } = await show({ section: "ai", focus: "usage", usage: true });
    const title = within(screen.getByTestId("usagePrefs")).getByRole("heading", { name: "사용량" });
    expect(win().getByRole("button", { current: "page" })).toHaveTextContent("AI");
    expect(title).toHaveFocus();
    expect(scroll).toHaveBeenCalledExactlyOnceWith({ block: "start" });
    expect(scroll.mock.contexts[0]).toBe(title);

    await userEvent.keyboard("{Escape}");
    expect(opener).toHaveFocus();
  });

  it("focus 없이 열면 사용량 묶음이 있어도 창에 포커스, 스크롤하지 않는다", async () => {
    const scroll = spyScroll();
    await show({ usage: true });
    expect(screen.getByTestId("usagePrefs")).toBeInTheDocument();
    expect(screen.getByTestId("settings")).toHaveFocus();
    expect(scroll).not.toHaveBeenCalled();
  });
});

describe("SettingsWindow 절 이동(T12.11)", () => {
  it("목록을 누르면 그 절로 바뀌고 현재 표시가 옮겨 간다", async () => {
    await show();
    await userEvent.click(tab("스킬"));
    expectSection("스킬", "skillsSection");
    expect(screen.queryByTestId("aiSection")).not.toBeInTheDocument();
    await userEvent.click(tab("일반"));
    expectSection("일반", "generalSection");
    await userEvent.click(tab("정보"));
    expectSection("정보", "aboutSection");
    expect(await win().findByText("버전 0.0.1")).toBeInTheDocument();
    await userEvent.click(tab("AI"));
    expectSection("AI", "aiSection");
    expect(win().getAllByRole("button", { current: "page" })).toHaveLength(1);
  });

  it("키보드 Tab 으로 목록에 가서 Enter·Space 로 절을 바꾼다", async () => {
    await show();
    await userEvent.tab();
    await userEvent.tab();
    await userEvent.tab();
    await userEvent.tab();
    expect(tab("일반")).toHaveFocus();
    await userEvent.keyboard("{Enter}");
    expectSection("일반", "generalSection");
    await userEvent.tab();
    expect(tab("정보")).toHaveFocus();
    await userEvent.keyboard(" ");
    expectSection("정보", "aboutSection");
    expect(tab("정보")).toHaveFocus();
  });

  it.each([
    ["skills", "스킬", "skillsSection"],
    ["general", "일반", "generalSection"],
    ["about", "정보", "aboutSection"],
  ] as const)("시작 절 %s → 그 절부터, 다른 절을 보다 닫고 다시 열어도 시작 절부터", async (section, name, testId) => {
    const { opener } = await show({ section });
    expectSection(name, testId);
    await userEvent.click(tab("AI"));
    expectSection("AI", "aiSection");
    await userEvent.keyboard("{Escape}");
    await userEvent.click(opener);
    expectSection(name, testId);
  });
});

describe("설정 창 안 대화상자", () => {
  it("스킬 폼·삭제 확인: Tab 은 그 창 안만 돌고(본문 칸 포함) Esc 는 그 창만 닫는다", async () => {
    const mine = { name: "brand-tone", title: "우리 매장 말투", description: "", when: "manual", where: ["generate"], enabled: true, builtin: false, bodyBytes: 1 };
    m.skills.list.mockResolvedValue([mine]);
    const { onClose } = await show({ section: "skills" });
    await userEvent.click(await win().findByRole("button", { name: "새 스킬" }));
    const form = within(screen.getByTestId("skillForm"));
    const save = form.getByRole("button", { name: "저장" });
    act(() => save.focus());
    await userEvent.tab();
    expect(form.getByLabelText("이름")).toHaveFocus();
    await userEvent.tab({ shift: true });
    expect(save).toHaveFocus();
    act(() => form.getByLabelText("본문").focus());
    await userEvent.tab();
    expect(form.getByRole("radio", { name: "부를 때만" })).toHaveFocus();
    await userEvent.keyboard("{Escape}");
    expect(screen.queryByTestId("skillForm")).not.toBeInTheDocument();

    await userEvent.click(win().getByRole("button", { name: "우리 매장 말투 더 보기" }));
    await userEvent.click(screen.getByRole("menuitem", { name: "삭제" }));
    const confirm = within(screen.getByTestId("skillDelete"));
    const cancel = confirm.getByRole("button", { name: "취소" });
    expect(cancel).toHaveFocus();
    await userEvent.tab();
    await userEvent.tab();
    expect(cancel).toHaveFocus();
    await userEvent.tab({ shift: true });
    expect(confirm.getByRole("button", { name: "삭제" })).toHaveFocus();
    await userEvent.keyboard("{Escape}");
    expect(screen.queryByTestId("skillDelete")).not.toBeInTheDocument();
    expect(screen.getByTestId("settings")).toBeInTheDocument();
    expect(onClose).not.toHaveBeenCalled();
  });
});
