import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { AiOverview, settings } from "../../ipc";
import { makeOverview } from "../../ipc/overview.testkit";

const m = vi.hoisted(() => ({
  get: vi.fn(),
  recheck: vi.fn(),
  setEnabled: vi.fn(),
  login: vi.fn(),
  loginCancel: vi.fn(),
  loginCode: vi.fn(),
  logout: vi.fn(),
  openLink: vi.fn(),
  setModel: vi.fn(),
}));

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  settings: m,
}));

type State = NonNullable<settings.ConnRow["state"]>;
const SUBS: settings.SubId[] = ["claude", "codex", "agy"];
const NAME: Record<settings.SubId, string> = { claude: "Claude", codex: "Codex", agy: "Antigravity" };
const CHOICE: settings.ModelChoice = { model: null, cliDefault: true, effort: null, models: [], efforts: [] };
const ov = (over: Partial<Record<settings.SubId, State>> = {}): AiOverview =>
  makeOverview({
    order: [...SUBS],
    conns: SUBS.map((id) => {
      const state = over[id] ?? "connected";
      return { id, group: "sub", transport: "cli", state, lamp: "gray", direct: false, keyLast4: null, keyLocked: false, imageInput: true, choice: CHOICE };
    }),
  });

async function open(overview: AiOverview) {
  vi.resetModules();
  const { loadAiOverview } = await import("./index");
  const { AiSection } = await import("./AiSection");
  m.get.mockResolvedValueOnce(overview);
  render(<AiSection />);
  await act(() => loadAiOverview());
}

const card = (id: settings.SubId) => within(screen.getByTestId(`sub_${id}`));
const mainBtn = (id: settings.SubId) => screen.queryByTestId(`main_${id}`);
const moreBtn = (id: settings.SubId) => card(id).queryByRole("button", { name: `${NAME[id]} 더 보기` });
/** `⋯` 를 열어 항목 [글자, 꺼짐] 을 읽고 Esc 로 닫는다. 메뉴 단추가 없으면 null. */
async function menuOf(id: settings.SubId) {
  const more = moreBtn(id);
  if (!more) return null;
  await userEvent.click(more);
  const items = screen.getAllByRole("menuitem").map((b) => [b.textContent, b.getAttribute("aria-disabled") === "true"]);
  await userEvent.keyboard("{Escape}");
  return items;
}

beforeEach(() => {
  Object.values(m).forEach((f) => f.mockReset());
});

const SWITCH = "다른 계정으로 로그인";
const RECHECK = "다시 확인";
const DROP = "이 앱에서 쓰지 않기";

describe("T21.14 구독 카드 주 버튼·⋯ (화면)", () => {
  it.each<[State, string | null, boolean, string[] | null]>([
    ["connected", "로그아웃", false, [SWITCH, RECHECK, DROP]],
    ["loginNeeded", "로그인", false, [RECHECK, DROP]],
    ["notInstalled", "공식 설치 안내", false, [RECHECK, DROP]],
    ["notSubscription", SWITCH, false, ["로그아웃", RECHECK, DROP]],
    ["freeBlocked", SWITCH, false, ["로그아웃", RECHECK, DROP]],
    ["checkFailed", RECHECK, false, [DROP]],
    ["checking", "확인 중…", true, [DROP]],
    ["disabled", "다시 쓰기", false, null],
    ["loggingIn", null, false, null],
  ])("%s → 주 %s(꺼짐 %s) · ⋯ %j", async (state, main, off, items) => {
    await open(ov({ claude: state }));
    const b = mainBtn("claude");
    expect(b?.textContent ?? null).toBe(main);
    if (b) expect(b.hasAttribute("disabled")).toBe(off);
    expect(await menuOf("claude")).toEqual(items && items.map((t) => [t, false]));
  });

  it("Antigravity: 주 버튼 없음(자리는 비워 둠), ⋯ 에 다시 확인·쓰지 않기만", async () => {
    await open(ov({ agy: "loginNeeded" }));
    expect(mainBtn("agy")).toBeNull();
    const slot = screen.getByTestId("sub_agy").children[3];
    expect(slot.tagName).toBe("SPAN");
    expect(slot).toBeEmptyDOMElement();
    expect(await menuOf("agy")).toEqual([
      [RECHECK, false],
      [DROP, false],
    ]);
    expect(await menuOf("codex")).toEqual([
      [SWITCH, false],
      [RECHECK, false],
      [DROP, false],
    ]);
  });

  it("다른 카드 로그인 중 → 계정 바꾸기·로그아웃 꺼짐, 다시 확인·쓰지 않기는 켬, 꺼진 항목은 눌러도 아무 일 없음", async () => {
    const user = userEvent.setup();
    await open(ov({ claude: "loginNeeded" }));
    m.login.mockReturnValueOnce(new Promise(() => {}));
    await user.click(screen.getByRole("button", { name: "Claude 로그인" }));
    expect(mainBtn("claude")).toHaveTextContent("로그인 취소");
    expect(moreBtn("claude")).toBeNull();
    expect(mainBtn("codex")).toBeDisabled();
    expect(await menuOf("codex")).toEqual([
      [SWITCH, true],
      [RECHECK, false],
      [DROP, false],
    ]);
    await user.click(moreBtn("codex")!);
    await user.click(screen.getByRole("menuitem", { name: SWITCH }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(screen.getByRole("menu")).toBeInTheDocument();
  });

  it("⋯ 항목 다시 확인 → recheck 한 번, 메뉴 닫히고 단추로 포커스", async () => {
    await open(ov());
    m.recheck.mockResolvedValueOnce(ov());
    await userEvent.click(moreBtn("claude")!);
    await userEvent.click(screen.getByRole("menuitem", { name: RECHECK }));
    expect(m.recheck).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    expect(moreBtn("claude")).toHaveFocus();
  });

  it("메뉴 키보드: 열면 첫 항목, ↑↓ 순환, Esc 는 메뉴만 닫고 연 단추로", async () => {
    const user = userEvent.setup();
    await open(ov());
    const outer = vi.fn();
    document.addEventListener("keydown", outer);
    const more = moreBtn("codex")!;
    more.focus();
    await user.keyboard("{Enter}");
    expect(more).toHaveAttribute("aria-expanded", "true");
    const items = screen.getAllByRole("menuitem");
    expect(items[0]).toHaveFocus();
    await user.keyboard("{ArrowDown}");
    expect(items[1]).toHaveFocus();
    await user.keyboard("{ArrowUp}{ArrowUp}");
    expect(items[2]).toHaveFocus();
    await user.keyboard("{ArrowDown}");
    expect(items[0]).toHaveFocus();
    await user.keyboard("{Escape}");
    document.removeEventListener("keydown", outer);
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    expect(more).toHaveFocus();
    expect(more).toHaveAttribute("aria-expanded", "false");
    expect(outer).not.toHaveBeenCalledWith(expect.objectContaining({ key: "Escape" }));
  });
});
