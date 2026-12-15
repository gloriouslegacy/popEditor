import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { AppError, type settings } from "../../ipc";
import { makeOverview } from "../../ipc/overview.testkit";
import { formatError } from "../../ui/messages";

type General = settings.General;

// 저장소는 모듈 단위 상태라 resetModules 로 새로 불러온다. 그때도 같은 모의 함수를 쓰도록 hoisted.
const m = vi.hoisted(() => ({
  app: { version: vi.fn() },
  update: { check: vi.fn(), install: vi.fn() },
  settings: { get: vi.fn(), setGeneral: vi.fn(), openLink: vi.fn() },
}));
vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  ...m,
}));

const DEFAULTS: General = { theme: "system", chatFont: "medium", spellcheck: true, autoUpdate: true, language: "system" };
const SAVE_FAILED = new AppError("E_SAVE", "settings_set_general E_SAVE", { path: "settings.json" });

beforeEach(() => {
  m.settings.get.mockReset().mockResolvedValue(makeOverview());
  m.settings.setGeneral.mockReset().mockImplementation(async (g: General) => g);
  m.settings.openLink.mockReset().mockResolvedValue(undefined);
  m.app.version.mockReset().mockResolvedValue("0.0.1");
  m.update.check.mockReset().mockResolvedValue({ status: "none" });
});

async function show(general: General = DEFAULTS) {
  m.settings.get.mockResolvedValue(makeOverview({ general }));
  vi.resetModules();
  const ai = await import("./aiStore");
  const { GeneralSection } = await import("./GeneralSection");
  const { AboutSection } = await import("./AboutSection");
  const onUpdateFound = vi.fn();
  render(
    <>
      <GeneralSection />
      <AboutSection onUpdateFound={onUpdateFound} />
    </>,
  );
  await act(async () => void ai.load());
  return onUpdateFound;
}
const gen = () => within(screen.getByTestId("generalSection"));
const about = () => within(screen.getByTestId("aboutSection"));
const radio = (group: string, name: string) => within(gen().getByRole("radiogroup", { name: group })).getByRole("radio", { name });
const theme = (name: string) => radio("테마", name);
const font = (name: string) => radio("AI 창 글자 크기", name);
const lang = (name: string) => radio("화면 언어", name);
const spell = () => gen().getByRole("switch", { name: "AI 대화 맞춤법 검사" });
const autoSw = () => about().getByRole("switch", { name: "자동으로 업데이트 확인" });
const checkBtn = () => about().getByRole("button", { name: "지금 확인" });

function deferred<T>() {
  let resolve!: (v: T) => void;
  let reject!: (e: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

describe("T12.24 일반 절 기본값·저장", () => {
  it("기본값(시스템 설정·보통·맞춤법 켬)이 이름 있는 라디오 그룹·스위치로 보인다", async () => {
    await show();
    expect(theme("시스템 설정")).toBeChecked();
    expect(theme("다크")).not.toBeChecked();
    expect(theme("라이트")).not.toBeChecked();
    expect(font("보통")).toBeChecked();
    expect(spell()).toHaveAttribute("aria-checked", "true");
  });

  it("세 항목을 바꾸면 General 전체를 바뀐 값으로 저장한다", async () => {
    await show();
    const user = userEvent.setup();
    await user.click(theme("라이트"));
    expect(m.settings.setGeneral).toHaveBeenLastCalledWith({ ...DEFAULTS, theme: "light" });
    expect(theme("라이트")).toBeChecked();
    await user.click(font("크게"));
    expect(m.settings.setGeneral).toHaveBeenLastCalledWith({ ...DEFAULTS, theme: "light", chatFont: "large" });
    await user.click(spell());
    expect(m.settings.setGeneral).toHaveBeenLastCalledWith({ ...DEFAULTS, theme: "light", chatFont: "large", spellcheck: false });
    expect(spell()).toHaveAttribute("aria-checked", "false");
    expect(m.settings.setGeneral).toHaveBeenCalledTimes(3);
  });

  it("키보드 화살표로 고르면 저장한다", async () => {
    await show();
    const user = userEvent.setup();
    theme("시스템 설정").focus();
    await user.keyboard("{ArrowRight}");
    expect(m.settings.setGeneral).toHaveBeenCalledExactlyOnceWith({ ...DEFAULTS, theme: "dark" });
    expect(theme("다크")).toBeChecked();
  });

  it("저장 중에는 바꾼 값을 보이고 모든 칸을 막아 다시 저장하지 않는다", async () => {
    await show();
    const user = userEvent.setup();
    const save = deferred<General>();
    m.settings.setGeneral.mockReturnValueOnce(save.promise);
    await user.click(theme("라이트"));
    expect(theme("라이트")).toBeChecked();
    expect(theme("다크")).toHaveAttribute("aria-disabled", "true");
    expect(spell()).toHaveAttribute("aria-disabled", "true");
    await user.click(theme("다크"));
    await user.click(spell());
    await user.click(font("작게"));
    expect(m.settings.setGeneral).toHaveBeenCalledOnce();
    expect(theme("라이트")).toBeChecked();
    await act(async () => save.resolve({ ...DEFAULTS, theme: "light" }));
    expect(theme("라이트")).toBeChecked();
    expect(theme("다크")).toHaveAttribute("aria-disabled", "false");
  });

  it("E_SAVE 로 실패하면 저장된 값으로 되돌리고 오류 문구를 보인다", async () => {
    await show();
    const user = userEvent.setup();
    m.settings.setGeneral.mockRejectedValueOnce(SAVE_FAILED);
    await user.click(theme("다크"));
    expect(theme("시스템 설정")).toBeChecked();
    expect(theme("다크")).not.toBeChecked();
    expect(gen().getByRole("alert")).toHaveTextContent(formatError(SAVE_FAILED));
    await user.click(spell());
    expect(m.settings.setGeneral).toHaveBeenLastCalledWith({ ...DEFAULTS, spellcheck: false });
    expect(gen().queryByRole("alert")).not.toBeInTheDocument();
  });
});

describe("T14.7 일반 절 화면 언어", () => {
  it("테마 줄 바로 아래에 시스템 설정·한국어·English 로 보이고 저장된 값이 골라져 있다", async () => {
    await show({ ...DEFAULTS, language: "en" });
    const group = (name: string) => gen().getByRole("radiogroup", { name });
    expect(gen().getAllByRole("radiogroup").slice(0, 2)).toEqual([group("테마"), group("화면 언어")]);
    expect(lang("시스템 설정")).not.toBeChecked();
    expect(lang("한국어")).not.toBeChecked();
    expect(lang("English")).toBeChecked();
  });

  it.each([
    ["한국어", "ko"],
    ["English", "en"],
  ] as const)("%s 를 고르면 General 전체를 language %s 로 저장한다", async (name, language) => {
    await show();
    await userEvent.setup().click(lang(name));
    expect(m.settings.setGeneral).toHaveBeenCalledExactlyOnceWith({ ...DEFAULTS, language });
    expect(lang(name)).toBeChecked();
  });

  it("저장이 E_SAVE 로 실패하면 이전 언어로 되돌리고 오류 문구를 보인다", async () => {
    await show({ ...DEFAULTS, language: "ko" });
    m.settings.setGeneral.mockRejectedValueOnce(SAVE_FAILED);
    await userEvent.setup().click(lang("English"));
    expect(m.settings.setGeneral).toHaveBeenCalledExactlyOnceWith({ ...DEFAULTS, language: "en" });
    expect(lang("한국어")).toBeChecked();
    expect(lang("English")).not.toBeChecked();
    expect(gen().getByRole("alert")).toHaveTextContent(formatError(SAVE_FAILED));
  });
});

describe("T1.11 정보 절 지금 확인·자동 확인", () => {
  it("버전을 보이고, 지금 확인이 최신이면 `최신 버전입니다.`", async () => {
    const onUpdateFound = await show();
    expect(await about().findByText("버전 0.0.1")).toBeInTheDocument();
    await userEvent.setup().click(checkBtn());
    expect(m.update.check).toHaveBeenCalledOnce();
    expect(about().getByRole("status")).toHaveTextContent("최신 버전입니다.");
    expect(onUpdateFound).not.toHaveBeenCalled();
  });

  it("새 버전이면 부른 쪽으로 넘기고 절에는 문구를 남기지 않는다", async () => {
    const onUpdateFound = await show();
    m.update.check.mockResolvedValueOnce({ status: "available", version: "0.2.0" });
    await userEvent.setup().click(checkBtn());
    expect(onUpdateFound).toHaveBeenCalledExactlyOnceWith({ status: "available", version: "0.2.0" });
    expect(about().getByRole("status")).toHaveTextContent("");
  });

  it.each([
    ["failed 응답", () => m.update.check.mockResolvedValueOnce({ status: "failed" })],
    ["ipc 실패", () => m.update.check.mockRejectedValueOnce(new AppError("E_IPC", "update_check E_IPC", { cmd: "update_check" }))],
  ])("%s → `업데이트를 확인하지 못했습니다`", async (_name, arrange) => {
    await show();
    arrange();
    await userEvent.setup().click(checkBtn());
    expect(about().getByRole("status")).toHaveTextContent("업데이트를 확인하지 못했습니다");
  });

  it("확인 중에는 버튼을 막고 다시 누르면 무시한다", async () => {
    await show();
    const user = userEvent.setup();
    const check = deferred<{ status: "none" }>();
    m.update.check.mockReturnValueOnce(check.promise);
    await user.click(checkBtn());
    expect(checkBtn()).toHaveAttribute("aria-disabled", "true");
    expect(about().getByRole("status")).toHaveTextContent("확인 중…");
    await user.click(checkBtn());
    expect(m.update.check).toHaveBeenCalledOnce();
    await act(async () => check.resolve({ status: "none" }));
    expect(checkBtn()).toHaveAttribute("aria-disabled", "false");
    expect(about().getByRole("status")).toHaveTextContent("최신 버전입니다.");
  });

  it("자동 확인 스위치는 autoUpdate 를 저장하고, 끔이어도 지금 확인은 확인한다", async () => {
    await show({ ...DEFAULTS, autoUpdate: false });
    const user = userEvent.setup();
    expect(autoSw()).toHaveAttribute("aria-checked", "false");
    expect(autoSw()).toHaveAccessibleDescription("앱을 켤 때 새 버전이 있는지 확인합니다.");
    await user.click(checkBtn());
    expect(m.update.check).toHaveBeenCalledOnce();
    await user.click(autoSw());
    expect(m.settings.setGeneral).toHaveBeenCalledExactlyOnceWith({ ...DEFAULTS, autoUpdate: true });
    expect(autoSw()).toHaveAttribute("aria-checked", "true");
  });

  it("자동 확인 저장이 실패하면 스위치를 되돌리고 오류를 보인다", async () => {
    await show();
    m.settings.setGeneral.mockRejectedValueOnce(SAVE_FAILED);
    await userEvent.setup().click(autoSw());
    expect(autoSw()).toHaveAttribute("aria-checked", "true");
    expect(about().getByRole("alert")).toHaveTextContent(formatError(SAVE_FAILED));
  });

  it("오픈 소스 링크는 백엔드에 `source` 대상으로 연다", async () => {
    await show();
    await userEvent.setup().click(about().getByRole("button", { name: "GitHub에서 보기" }));
    expect(m.settings.openLink).toHaveBeenCalledExactlyOnceWith("source");
  });
});
