import { StrictMode } from "react";
import { beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { ExportScreen } from "../features/export";
import { AppError, app, smoke, update, type AiOverview, type settings } from "../ipc";
import { makeOverview } from "../ipc/overview.testkit";
import { AppFrame } from "./AppFrame";
import { SCREENS, type Screen, type ScreenId } from "./screens";

// aiStore 는 모듈 단위 상태라 배지 테스트는 resetModules 로 새로 불러온다. 그때도 같은 모의 함수를 쓰도록 hoisted.
const m = vi.hoisted(() => ({
  app: { version: vi.fn() },
  update: { check: vi.fn(), install: vi.fn() },
  smoke: { ready: vi.fn() },
  settings: { get: vi.fn(), recheck: vi.fn(), setOrder: vi.fn(), saveKey: vi.fn(), removeKey: vi.fn(), usage: vi.fn() },
}));

vi.mock("../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../ipc")>()),
  ...m,
}));

const checkMock = vi.mocked(update.check);
const readyMock = vi.mocked(smoke.ready);
const versionMock = vi.mocked(app.version);

const CHECK_FAILED = "업데이트를 확인하지 못했습니다";

beforeEach(() => {
  checkMock.mockReset();
  readyMock.mockReset().mockResolvedValue(undefined);
  versionMock.mockReset().mockResolvedValue("0.0.1");
  // 기본은 첫 확인이 끝나지 않은 상태(배지 "확인 중").
  m.settings.get.mockReset().mockReturnValue(new Promise(() => {}));
});

describe("AppFrame 업데이트 확인", () => {
  // 시작 확인은 settings_get 응답(자동 확인 켬) 뒤에 돈다. aiStore 는 이 파일 첫 테스트에서 한 번만 받는다.
  beforeEach(() => {
    m.settings.get.mockResolvedValue(makeOverview());
  });

  it("none → 알림줄·상태줄 문구 없음, smoke.ready(home, none) 1회", async () => {
    checkMock.mockResolvedValueOnce({ status: "none" });
    render(<AppFrame />);
    await waitFor(() => expect(readyMock).toHaveBeenCalledOnce());
    expect(readyMock).toHaveBeenCalledWith({ screen: "home", update: "none" });
    expect(checkMock).toHaveBeenCalledOnce();
    expect(screen.queryByText(/새 버전/)).not.toBeInTheDocument();
    expect(screen.queryByText(CHECK_FAILED)).not.toBeInTheDocument();
  });

  it("available → 알림줄 표시, smoke.ready update=available:<ver>", async () => {
    checkMock.mockResolvedValueOnce({ status: "available", version: "0.2.0" });
    render(<AppFrame />);
    expect(await screen.findByText("새 버전 0.2.0 —")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "지금 재시작" })).toBeInTheDocument();
    await waitFor(() => expect(readyMock).toHaveBeenCalledWith({ screen: "home", update: "available:0.2.0" }));
    expect(screen.queryByText(CHECK_FAILED)).not.toBeInTheDocument();
  });

  it("failed → 상태줄 문구, 알림줄 없음, smoke.ready update=failed", async () => {
    checkMock.mockResolvedValueOnce({ status: "failed" });
    render(<AppFrame />);
    expect(await screen.findByText(CHECK_FAILED)).toBeInTheDocument();
    expect(screen.queryByText(/새 버전/)).not.toBeInTheDocument();
    await waitFor(() => expect(readyMock).toHaveBeenCalledWith({ screen: "home", update: "failed" }));
  });

  it("check 가 E_IPC 로 실패해도 failed 와 같이 상태줄 문구로 보인다", async () => {
    checkMock.mockRejectedValueOnce(new AppError("E_IPC", "update_check E_IPC", { cmd: "update_check" }));
    render(<AppFrame />);
    expect(await screen.findByText(CHECK_FAILED)).toBeInTheDocument();
    await waitFor(() => expect(readyMock).toHaveBeenCalledWith({ screen: "home", update: "failed" }));
  });

  it("smoke.ready 는 확인이 끝난 뒤 그때의 화면으로 1회 부른다", async () => {
    let resolveCheck: (v: update.UpdateCheck) => void = () => {};
    checkMock.mockReturnValueOnce(new Promise((r) => (resolveCheck = r)));
    render(<AppFrame />);
    await userEvent.click(screen.getByRole("button", { name: "프리셋" }));
    expect(readyMock).not.toHaveBeenCalled();
    resolveCheck({ status: "none" });
    await waitFor(() => expect(readyMock).toHaveBeenCalledOnce());
    expect(readyMock).toHaveBeenCalledWith({ screen: "presets", update: "none" });
  });

  it("StrictMode 에서도 update.check·smoke.ready 는 각 1회", async () => {
    checkMock.mockResolvedValue({ status: "none" });
    render(
      <StrictMode>
        <AppFrame />
      </StrictMode>,
    );
    await waitFor(() => expect(readyMock).toHaveBeenCalled());
    expect(checkMock).toHaveBeenCalledOnce();
    expect(readyMock).toHaveBeenCalledOnce();
  });

  it("smoke.ready 실패는 삼키고 화면은 계속", async () => {
    checkMock.mockResolvedValueOnce({ status: "none" });
    readyMock.mockRejectedValueOnce(new AppError("E_IPC", "smoke_ready E_IPC", { cmd: "smoke_ready" }));
    render(<AppFrame />);
    await waitFor(() => expect(readyMock).toHaveBeenCalledOnce());
    expect(screen.getByRole("heading", { name: "홈" })).toBeInTheDocument();
  });
});

/** 이 테스트 동안만 등록표의 화면 컴포넌트를 바꾼다. */
function swapScreen(id: ScreenId, component: Screen["component"]) {
  const entry = SCREENS.find((s) => s.id === id)!;
  const original = entry.component;
  entry.component = component;
  onTestFinished(() => {
    entry.component = original;
  });
}

describe("AppFrame 화면·상태줄", () => {
  beforeEach(() => {
    checkMock.mockResolvedValue({ status: "none" });
  });

  it("탭 클릭 → 화면 제목이 바뀌고 그 탭만 aria-current (T1.9)", async () => {
    render(<AppFrame />);
    const nav = within(screen.getByRole("navigation", { name: "화면 이동" }));
    expect(screen.getByRole("heading", { name: "홈" })).toBeInTheDocument();
    expect(nav.getByRole("button", { current: "page" })).toHaveTextContent("홈");
    await userEvent.click(nav.getByRole("button", { name: "편집" }));
    expect(screen.getByRole("heading", { name: "편집" })).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "홈" })).not.toBeInTheDocument();
    expect(nav.getByRole("button", { current: "page" })).toHaveTextContent("편집");
  });

  it("상태줄에 v 접두 버전과 connBadge", async () => {
    const Frame = await freshFrame();
    render(<Frame />);
    expect(await screen.findByText("v0.0.1")).toBeInTheDocument();
    expect(screen.getByTestId("connBadge")).toHaveTextContent("AI: 확인 중");
  });

  it.each(["편집", "출력"])("열린 프로젝트 없이 %s → 안내, 모든 프로젝트 보기 → 프로젝트 화면 (T1.10)", async (name) => {
    render(<AppFrame />);
    await userEvent.click(screen.getByRole("button", { name }));
    expect(screen.getByRole("heading", { name })).toBeInTheDocument();
    expect(screen.getByText("프로젝트를 먼저 여세요.")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "모든 프로젝트 보기" }));
    expect(screen.getByRole("heading", { name: "프로젝트" })).toBeInTheDocument();
    expect(screen.queryByText("프로젝트를 먼저 여세요.")).not.toBeInTheDocument();
  });

  it("navigate(editor, id) → 편집 화면에 projectId 전달, 탭으로 옮겨도 유지", async () => {
    swapScreen("home", ({ navigate }) => <button onClick={() => navigate("editor", "p1")}>열기</button>);
    swapScreen("editor", ({ projectId }) => <p>편집 중 {projectId}</p>);
    swapScreen("export", ({ projectId }) => <p>출력할 것 {projectId}</p>);
    render(<AppFrame />);
    await userEvent.click(screen.getByRole("button", { name: "열기" }));
    expect(screen.getByText("편집 중 p1")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "출력" }));
    expect(screen.getByText("출력할 것 p1")).toBeInTheDocument();
  });

  it("열린 프로젝트가 있으면 탭 줄 출력 → 출력 화면, 편집으로 돌아가기 → 편집 화면 (F9)", async () => {
    expect(SCREENS.find((s) => s.id === "export")!.component).toBe(ExportScreen);
    swapScreen("home", ({ navigate }) => <button onClick={() => navigate("editor", "p1")}>열기</button>);
    swapScreen("editor", ({ projectId }) => <p>편집 중 {projectId}</p>);
    render(<AppFrame />);
    await userEvent.click(screen.getByRole("button", { name: "열기" }));
    await userEvent.click(screen.getByRole("button", { name: "출력" }));
    expect(screen.queryByText("프로젝트를 먼저 여세요.")).not.toBeInTheDocument();
    await userEvent.click(await screen.findByRole("button", { name: "편집으로 돌아가기" }));
    expect(screen.getByText("편집 중 p1")).toBeInTheDocument();
  });

  it("화면이 openSettings(skills) → 설정 창 스킬 절, 닫고 탭 줄 설정으로 다시 열면 AI 절 (F15)", async () => {
    swapScreen("home", ({ openSettings }) => <button onClick={() => openSettings?.("skills")}>스킬 열기</button>);
    render(<AppFrame />);
    const current = () => within(screen.getByRole("navigation", { name: "설정 절" })).getByRole("button", { current: "page" });
    await userEvent.click(screen.getByRole("button", { name: "스킬 열기" }));
    expect(current()).toHaveTextContent("스킬");
    await userEvent.click(screen.getByTestId("close"));
    await userEvent.click(screen.getByRole("button", { name: "설정" }));
    expect(current()).toHaveTextContent("AI");
    await userEvent.click(screen.getByTestId("close"));
    await userEvent.click(screen.getByRole("button", { name: "스킬 열기" }));
    await userEvent.click(screen.getByTestId("close"));
    await userEvent.click(within(screen.getByTestId("connBadge")).getByRole("button"));
    expect(current()).toHaveTextContent("AI");
  });
});

describe("AppFrame 창 끌어 놓기", () => {
  beforeEach(() => {
    checkMock.mockResolvedValue({ status: "none" });
  });

  const FILES = { dataTransfer: { types: ["Files"] } };
  const TEXT = { dataTransfer: { types: ["text/plain"] } };

  it("칸 밖에 놓은 파일은 기본 동작(웹뷰 이동)을 취소하고, 화면의 drop 처리는 그대로 받는다", () => {
    const onDrop = vi.fn();
    swapScreen("home", () => <div data-testid="zone" onDrop={onDrop} />);
    const { unmount } = render(<AppFrame />);
    // fireEvent 는 preventDefault 되면 false 를 돌려준다.
    expect(fireEvent.dragOver(document.body, FILES)).toBe(false);
    expect(fireEvent.drop(document.body, FILES)).toBe(false);
    expect(fireEvent.drop(screen.getByTestId("zone"), FILES)).toBe(false);
    expect(onDrop).toHaveBeenCalledOnce();
    unmount();
    expect(fireEvent.drop(document.body, FILES)).toBe(true);
  });

  it("텍스트 끌기(파일 아님)는 취소하지 않는다", () => {
    render(<AppFrame />);
    expect(fireEvent.dragOver(document.body, TEXT)).toBe(true);
    expect(fireEvent.drop(document.body, TEXT)).toBe(true);
  });
});

type Conn = AiOverview["conns"][number];
type SubId = settings.SubId;
type SubRow = [SubId, NonNullable<Conn["state"]>, NonNullable<Conn["lamp"]>];

const sub = ([id, state, lamp]: SubRow): Conn => ({
  id,
  group: "sub",
  transport: "cli",
  state,
  lamp,
  auto: state === "connected",
  direct: state === "connected" || state === "notSubscription",
  keyLast4: null,
  keyLocked: false,
  imageInput: true,
  choice: { model: null, cliDefault: true, effort: null, models: [], efforts: [] },
});

/** 구독 3개(우선순위 순) 연결 행과 같은 점을 가진 배지. */
const board = (auto: SubId | null, state: AiOverview["connBadge"]["state"], subs: SubRow[]): AiOverview =>
  makeOverview({
    order: subs.map(([id]) => id),
    conns: subs.map(sub),
    auto,
    connBadge: { state, dots: subs.map(([id, , lamp]) => ({ id, lamp })) },
  });

// 명세 F12 예시 꼴: Claude 로그인 필요·Codex 설치되지 않음·Antigravity 연결됨 → 자동 agy, 점 회색·회색·초록.
const EXAMPLE = board("agy", "conn", [
  ["claude", "loginNeeded", "gray"],
  ["codex", "notInstalled", "gray"],
  ["agy", "connected", "green"],
]);

const SUBS: SubId[] = ["claude", "codex", "agy"];
const NONE_INSTALLED = board(null, "none", SUBS.map((id) => [id, "notInstalled", "gray"]));

const CLAUDE_CONN = sub(["claude", "connected", "green"]);

/** 키·OpenRouter 행. direct = 읽을 수 있는 키가 있음. */
const http = (id: settings.ConnId, group: "key" | "free", direct: boolean): Conn => ({
  ...sub(["claude", "checking", "gray"]),
  id,
  group,
  transport: "http",
  state: null,
  lamp: null,
  auto: false,
  direct,
  keyLast4: group === "key" && direct ? "1234" : null,
});

// Anthropic 키 잠김·OpenAI·Google 키 없음 → 셋 다 배지에서 빠진다.
const KEYS = [{ ...http("anthropic", "key", false), keyLast4: "1234", keyLocked: true }, http("openai", "key", false), http("google", "key", false)];

/** 끝나지 않는 사용량 조회와 jsdom 에 없는 ResizeObserver. */
function stubUsage() {
  vi.stubGlobal("ResizeObserver", class { observe() {} disconnect() {} });
  onTestFinished(() => void vi.unstubAllGlobals());
  m.settings.usage.mockReset().mockReturnValue(new Promise(() => {}));
}

/** 배지의 점마다 [옆 글자, 점 색]. */
const dots = () =>
  screen.getAllByTestId("connBadgeDot").map((d) => [d.parentElement?.textContent, /green|red|gray|blue|yellow/.exec(d.className)?.[0]]);

/** aiStore(load 1회 표식·overview)를 비운 AppFrame. */
async function freshFrame() {
  vi.resetModules();
  return (await import("./AppFrame")).AppFrame;
}

describe("AppFrame AI 배지·설정 모달(F2·F12)", () => {
  beforeEach(() => {
    checkMock.mockResolvedValue({ status: "none" });
    // 연결됨 구독이 있으면 상태줄 사용량 묶음이 조회를 시작한다.
    stubUsage();
  });

  it("첫 응답 전 → AI: 확인 중, 회색 점 하나", async () => {
    const Frame = await freshFrame();
    render(<Frame />);
    expect(dots()).toEqual([["AI: 확인 중", "gray"]]);
  });

  it("응답이 checking → 연결 이름 없이 AI: 확인 중, 회색 점 하나", async () => {
    const reply = Promise.resolve<AiOverview>(board(null, "checking", SUBS.map((id) => [id, "checking", "gray"])));
    m.settings.get.mockReturnValueOnce(reply);
    const Frame = await freshFrame();
    render(<Frame />);
    await act(() => reply);
    expect(dots()).toEqual([["AI: 확인 중", "gray"]]);
  });

  it("명세 예시: agy 연결됨·Claude 로그인 필요·Codex 미설치·OpenRouter 키 → 기본 AI: Antigravity + 연결된 점 둘 (T12.27)", async () => {
    m.settings.get.mockResolvedValueOnce({ ...EXAMPLE, conns: [...EXAMPLE.conns, ...KEYS, http("openrouter", "free", true)] });
    const Frame = await freshFrame();
    render(<Frame />);
    const lead = await screen.findByText("기본 AI: Antigravity");
    expect(lead).toHaveAttribute("title", "연결 칩이 자동일 때 먼저 쓰는 AI");
    expect(dots()).toEqual([
      ["Antigravity", "green"],
      ["OpenRouter", "green"],
    ]);
  });

  it("구독 없이 키만 → 기본 AI 글자 없이 잠기지 않은 키 점만, 우선순위 순 구독이 키보다 앞 (T12.27)", async () => {
    const anthropic = http("anthropic", "key", true);
    m.settings.get.mockResolvedValueOnce({ ...NONE_INSTALLED, conns: [...NONE_INSTALLED.conns, anthropic, ...KEYS.slice(1)] });
    const Plain = await freshFrame();
    const { unmount } = render(<Plain />);
    expect(await screen.findByText("Anthropic 키")).toBeInTheDocument();
    expect(screen.queryByText(/기본 AI/)).not.toBeInTheDocument();
    expect(dots()).toEqual([["Anthropic 키", "green"]]);
    unmount();

    const order: SubId[] = ["agy", "claude", "codex"];
    const allSubs = board("agy", "conn", order.map((id) => [id, "connected", "green"]));
    m.settings.get.mockResolvedValueOnce({ ...allSubs, conns: [anthropic, ...SUBS.map((id) => sub([id, "connected", "green"]))] });
    const Frame = await freshFrame();
    render(<Frame />);
    await screen.findByText("기본 AI: Antigravity");
    expect(dots().map(([name]) => name)).toEqual(["Antigravity", "Claude", "Codex", "Anthropic 키"]);
  });

  it("연결된 것이 없으면 회색 점 + AI 연결 안 됨, 누르면 설정 창 AI 절 (T12.27)", async () => {
    m.settings.get.mockResolvedValueOnce({ ...NONE_INSTALLED, conns: [...NONE_INSTALLED.conns, ...KEYS, http("openrouter", "free", false)] });
    const Frame = await freshFrame();
    render(<Frame />);
    const badge = await screen.findByRole("button", { name: "AI 연결 안 됨" });
    expect(dots()).toEqual([["AI 연결 안 됨", "gray"]]);
    badge.focus();
    await userEvent.keyboard("{Enter}");
    const nav = screen.getByRole("navigation", { name: "설정 절" });
    expect(within(nav).getByRole("button", { current: "page" })).toHaveTextContent("AI");
  });

  it.each(["loggingIn", "notSubscription", "checkFailed", "freeBlocked", "disabled"] as const)(
    "구독 상태 %s → 배지에서 뺀다 (T12.27)",
    async (state) => {
      m.settings.get.mockResolvedValueOnce(board("codex", "conn", [["claude", state, "gray"], ...SUBS.slice(1).map((id): SubRow => [id, "connected", "green"])]));
      const Frame = await freshFrame();
      render(<Frame />);
      await screen.findByText("기본 AI: Codex");
      expect(dots().map(([name]) => name)).toEqual(["Codex", "Antigravity"]);
    },
  );

  it("배지 클릭 → 설정 모달 열림, 닫기 → 닫힘", async () => {
    m.settings.get.mockResolvedValueOnce(EXAMPLE);
    const Frame = await freshFrame();
    render(<Frame />);
    expect(screen.queryByTestId("settings")).not.toBeInTheDocument();
    await userEvent.click(await screen.findByRole("button", { name: /^기본 AI: Antigravity/ }));
    expect(screen.getByRole("dialog")).toBeInTheDocument();
    await userEvent.click(screen.getByTestId("close"));
    expect(screen.queryByTestId("settings")).not.toBeInTheDocument();
  });

  it("탭 줄 설정 → 화면 전환 없이 설정 모달, 강조는 그대로 (T1.9)", async () => {
    const Frame = await freshFrame();
    render(<Frame />);
    await userEvent.click(screen.getByRole("button", { name: "설정" }));
    expect(screen.getByTestId("settings")).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "홈" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "홈", current: "page" })).toBeInTheDocument();
  });

  it("연결된 구독이 있으면 배지 왼쪽에 사용량 묶음, 없으면 묶음 없음 (T13.1)", async () => {
    m.settings.get.mockResolvedValueOnce(NONE_INSTALLED);
    const Plain = await freshFrame();
    const { unmount } = render(<Plain />);
    await screen.findByText("AI 연결 안 됨");
    expect(document.getElementById("usage")).toBeNull();
    unmount();

    m.settings.get.mockResolvedValueOnce({ ...EXAMPLE, conns: [CLAUDE_CONN] });
    const Frame = await freshFrame();
    render(<Frame />);
    const chip = await screen.findByRole("button", { name: "Claude 사용량 확인 중" });
    expect(chip.compareDocumentPosition(screen.getByTestId("connBadge"))).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
  });

  it("StrictMode 에서도 사용량 조회는 연결당 1회", async () => {
    m.settings.get.mockResolvedValueOnce({ ...EXAMPLE, conns: [CLAUDE_CONN] });
    const Frame = await freshFrame();
    render(
      <StrictMode>
        <Frame />
      </StrictMode>,
    );
    await screen.findByRole("button", { name: "Claude 사용량 확인 중" });
    expect(m.settings.usage.mock.calls).toEqual([["claude", false]]);
  });

  it("StrictMode 에서도 settings_get 은 1회", async () => {
    m.settings.get.mockResolvedValueOnce(EXAMPLE);
    const Frame = await freshFrame();
    render(
      <StrictMode>
        <Frame />
      </StrictMode>,
    );
    expect(await screen.findByText("기본 AI: Antigravity")).toBeInTheDocument();
    expect(m.settings.get).toHaveBeenCalledOnce();
  });
});

describe("AppFrame 자동 업데이트 확인·지금 확인 (T1.11)", () => {
  const withAuto = (autoUpdate: boolean) => makeOverview({ general: { ...makeOverview().general, autoUpdate } });

  it("자동 확인 끔 → 시작 때 update.check 0회, 알림줄 없음, smoke.ready(home, none) 1회", async () => {
    m.settings.get.mockResolvedValueOnce(withAuto(false));
    const Frame = await freshFrame();
    render(<Frame />);
    await waitFor(() => expect(readyMock).toHaveBeenCalledOnce());
    expect(readyMock).toHaveBeenCalledWith({ screen: "home", update: "none" });
    expect(checkMock).not.toHaveBeenCalled();
    expect(screen.queryByText(/새 버전/)).not.toBeInTheDocument();
  });

  it.each([
    ["켬", () => m.settings.get.mockResolvedValueOnce(withAuto(true))],
    ["settings_get 실패(기본 켬)", () => m.settings.get.mockRejectedValueOnce(new AppError("E_IPC", "settings_get E_IPC", {}))],
  ])("%s → 시작 때 update.check 1회", async (_, arrange) => {
    arrange();
    checkMock.mockResolvedValue({ status: "none" });
    const Frame = await freshFrame();
    render(<Frame />);
    await waitFor(() => expect(readyMock).toHaveBeenCalledOnce());
    expect(checkMock).toHaveBeenCalledOnce();
  });

  /** 설정 창 정보 절의 `지금 확인` 을 누르고 창을 닫는다. */
  async function checkNow() {
    await userEvent.click(screen.getByRole("button", { name: "설정" }));
    await userEvent.click(screen.getByRole("button", { name: "정보" }));
    await userEvent.click(screen.getByRole("button", { name: "지금 확인" }));
    await userEvent.click(screen.getByTestId("close"));
  }

  it("자동 확인 끔이어도 지금 확인이 새 버전을 찾으면 알림줄, 나중에로 숨겨도 다시 찾으면 보이고 지금 재시작은 install", async () => {
    m.settings.get.mockResolvedValueOnce(withAuto(false));
    m.update.install.mockReset().mockResolvedValue(undefined);
    const Frame = await freshFrame();
    render(<Frame />);
    await waitFor(() => expect(readyMock).toHaveBeenCalledOnce());
    checkMock.mockResolvedValue({ status: "available", version: "0.3.0" });

    await checkNow();
    expect(await screen.findByText("새 버전 0.3.0 —")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "나중에" }));
    expect(screen.queryByText(/새 버전/)).not.toBeInTheDocument();

    await checkNow();
    expect(await screen.findByText("새 버전 0.3.0 —")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "지금 재시작" }));
    expect(m.update.install).toHaveBeenCalledOnce();
    expect(readyMock).toHaveBeenCalledOnce();
  });
});
