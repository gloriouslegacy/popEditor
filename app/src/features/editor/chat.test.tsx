import { useState } from "react";
import { describe, expect, it, vi } from "vitest";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ChatEntry } from "../../domain";
import type { AiOverview, ProviderRowDto } from "../../ipc";
import { makeOverview, withConns } from "../../ipc/overview.testkit";
import type { ChatPane as Pane } from "./ChatPane";

// resetModules 뒤에도 같은 모의 함수를 쓰도록 hoisted.
const m = vi.hoisted(() => ({ get: vi.fn() }));

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  settings: m,
}));

const row = (id: string, displayName: string, over: Partial<ProviderRowDto> = {}): ProviderRowDto => ({
  id,
  displayName,
  installed: true,
  login: "loggedIn",
  plan: "paid",
  imageInput: true,
  keySupported: true,
  keyLast4: null,
  keyLocked: false,
  unusableReason: null,
  dot: "green",
  choice: { model: null, effort: null, models: [], efforts: [] },
  ...over,
});

// Claude·Codex 사용 가능(기본 Claude), Gemini 는 로그인 안 됨.
const OV = withConns(
  makeOverview({
    rows: [
      row("claude", "Claude"),
      row("codex", "ChatGPT/Codex", { imageInput: false }),
      row("agy", "Gemini/Antigravity", { login: "loggedOut", unusableReason: "loggedOut", dot: "gray" }),
    ],
  }),
);

const NONE: AiOverview = withConns({
  ...OV,
  rows: OV.rows.map((r) => ({ ...r, installed: false, unusableReason: "notInstalled", dot: "gray" })),
  badge: "none",
  defaultProvider: null,
});

const CLAUDE = { id: "claude", name: "Claude" };
const AT = "2026-12-09T22:10:03+09:00";
const ENTRIES: ChatEntry[] = [
  { at: AT, user: "제목 더 크게, 가격은 빨간색", provider: CLAUDE, result: "ok", summary: "제목 72→96px, 가격 색 #E60012" },
  { at: AT, user: "배경을 더 밝게", provider: { id: "codex", name: "Codex" }, result: "failed", code: "E_TIMEOUT", message: "Codex 응답이 180초 안에 오지 않았습니다" },
  { at: AT, user: "로고 오른쪽으로", provider: CLAUDE, result: "failed", code: "E_CANCELLED", message: "취소했습니다" },
  { at: AT, user: "가격 더 크게", provider: CLAUDE, result: "notApplied" },
];

type Props = Parameters<typeof Pane>[0];

/** AI 개요 저장소는 모듈 단위라 테스트마다 새로 불러온다. overview null = 첫 상태 확인 전. */
async function load(overview: AiOverview | null = OV) {
  vi.resetModules();
  if (overview) m.get.mockResolvedValue(overview);
  const { loadAiOverview } = await import("../settings");
  const { ChatPane } = await import("./ChatPane");
  if (overview) await loadAiOverview();
  return ChatPane;
}

async function renderPane(over: Partial<Props> = {}, overview: AiOverview | null = OV) {
  const ChatPane = await load(overview);
  const props: Props = {
    entries: [],
    lastProvider: null,
    hasImage: false,
    text: "",
    onText: vi.fn(),
    busy: false,
    elapsed: 0,
    fail: null,
    onSend: vi.fn(),
    onCancel: vi.fn(),
    onRetry: vi.fn(),
    onOpenSettings: vi.fn(),
    ...over,
  };
  const view = render(<ChatPane {...props} />);
  return { props, view, ChatPane };
}

/** 입력칸 문장을 실제로 들고 있는 부르는 쪽(P24 훅 자리). Pane = load 가 돌려준 ChatPane. */
function Harness({ Pane: ChatPane, ...over }: Partial<Props> & { Pane: typeof Pane }) {
  const [text, setText] = useState("");
  return (
    <ChatPane
      entries={[]}
      lastProvider={null}
      hasImage={false}
      busy={false}
      elapsed={0}
      fail={null}
      onSend={vi.fn()}
      onCancel={vi.fn()}
      onRetry={vi.fn()}
      onOpenSettings={vi.fn()}
      {...over}
      text={text}
      onText={setText}
    />
  );
}

const send = () => screen.getByTestId<HTMLButtonElement>("send");
const composer = () => within(screen.getByTestId("composer"));
/** 연결은 입력칸 안 칩의 팝업에서 고른다(F12) — 칩을 눌러 묶음 `conn` 의 기본 모델 줄을 누른다. */
async function pickConn(conn: string) {
  await userEvent.click(screen.getByTestId("connChip"));
  const pop = within(screen.getByRole("dialog", { name: "연결과 모델" }));
  await userEvent.click(within(pop.getByRole("group", { name: new RegExp(`^${conn}`) })).getByRole("button", { name: /^기본 모델/ }));
}

describe("ChatPane 문장 (T7.8)", () => {
  it.each([
    ["빈 문장", ""],
    ["공백만", "   \n "],
  ])("%s → 보내기 비활성, 오류 줄 없음", async (_, text) => {
    await renderPane({ text });
    expect(send()).toBeDisabled();
    expect(composer().queryByRole("alert")).toBeNull();
  });

  it.each([
    ["1자", "가"],
    ["1000자", "가".repeat(1000)],
    ["1000 코드 포인트(UTF-16 2000)", "😀".repeat(1000)],
  ])("%s → 보내기 활성", async (_, text) => {
    await renderPane({ text });
    expect(send()).toBeEnabled();
    expect(composer().queryByRole("alert")).toBeNull();
  });

  it("1001자 → 보내기 비활성 + E_RANGE 칸 옆", async () => {
    await renderPane({ text: "가".repeat(1001) });
    expect(send()).toBeDisabled();
    expect(composer().getByRole("alert")).toHaveTextContent("E_RANGE: 수정 요청은(는) 1~1000 사이여야 합니다");
    expect(screen.getByLabelText("수정 요청")).toHaveAttribute("aria-invalid", "true");
  });

  it("입력 뒤 보내기 → 앞뒤 공백 뺀 문장과 자동 대상 연결", async () => {
    const onSend = vi.fn();
    render(<Harness Pane={await load()} onSend={onSend} />);
    await userEvent.type(screen.getByLabelText("수정 요청"), "  제목 더 크게 ");
    await userEvent.click(send());
    expect(onSend).toHaveBeenCalledExactlyOnceWith("제목 더 크게", "claude", null);
  });
});

describe("ChatPane 진행·실패 (T7.6·T7.3)", () => {
  it("작업 중 → 보내기 비활성, 경과 초 표시, 취소 → onCancel", async () => {
    const { props, view, ChatPane } = await renderPane({ text: "가격 강조", busy: true, elapsed: 3 });
    expect(send()).toBeDisabled();
    const progress = within(screen.getByTestId("edit-progress"));
    expect(progress.getByText("3초")).toBeInTheDocument();
    const cancel = progress.getByRole("button", { name: "취소" });
    expect(cancel).toHaveFocus();
    await userEvent.click(cancel);
    expect(props.onCancel).toHaveBeenCalledOnce();
    view.rerender(<ChatPane {...props} elapsed={4} />);
    expect(progress.getByText("4초")).toBeInTheDocument();
  });

  it("작업이 없으면 진행 표시 없음", async () => {
    await renderPane();
    expect(screen.queryByTestId("edit-progress")).toBeNull();
  });

  it("실패 → FailPanel 문구·다시 시도 → onRetry(same)", async () => {
    const fail = { phase: "failed" as const, error: { code: "E_TIMEOUT", message: "", params: { provider: "Claude", sec: "180" } }, provider: CLAUDE, retryOther: null };
    const { props } = await renderPane({ fail, text: "배경을 더 밝게" });
    const panel = within(screen.getByTestId("fail"));
    expect(panel.getByText(/^E_TIMEOUT: /)).toBeInTheDocument();
    await userEvent.click(panel.getByRole("button", { name: "다시 시도" }));
    expect(props.onRetry).toHaveBeenCalledExactlyOnceWith("same");
    expect(screen.getByLabelText("수정 요청")).toHaveValue("배경을 더 밝게");
  });

  it("실패 묶음은 수정용 제목·안내, 생성 문구 없음", async () => {
    const fail = { phase: "failed" as const, error: { code: "E_TIMEOUT", message: "", params: {} }, provider: CLAUDE, retryOther: null };
    await renderPane({ fail });
    const panel = within(screen.getByTestId("fail"));
    expect(panel.getByRole("heading", { name: "수정하지 못했습니다" })).toBeInTheDocument();
    expect(panel.getByText("입력한 수정 요청은 그대로 있습니다.")).toBeInTheDocument();
    expect(panel.queryByText("시안을 만들지 못했습니다")).toBeNull();
    expect(panel.queryByText("입력한 내용과 첨부 파일은 그대로 있습니다.")).toBeNull();
  });

  it("진행 문구는 status 역할, 경과 초 줄은 아님", async () => {
    await renderPane({ busy: true, elapsed: 3 });
    const status = within(screen.getByTestId("edit-progress")).getByRole("status");
    expect(status).toHaveTextContent(/^AI가 고치는 중입니다\.$/);
  });

  it("작업 중이면 실패 묶음 대신 진행", async () => {
    const fail = { phase: "failed" as const, error: { code: "E_TIMEOUT", message: "", params: {} }, provider: CLAUDE, retryOther: null };
    await renderPane({ fail, busy: true });
    expect(screen.queryByTestId("fail")).toBeNull();
    expect(screen.getByTestId("edit-progress")).toBeInTheDocument();
  });
});

describe("ChatPane 연결 (T7.9)", () => {
  it.each([
    ["사용 불가", "agy"],
    ["목록에 없음", "gone"],
    ["없음", null],
  ])("마지막 사용 연결 %s → 자동, 보내기 활성", async (_, last) => {
    await renderPane({ lastProvider: last, text: "가" });
    expect(screen.getByTestId("connChip")).toHaveTextContent("자동 · CLI 기본값");
    expect(send()).toBeEnabled();
  });

  it("사용 가능한 연결 없음 → 칩에 E_NO_PROVIDER 문구(alert 줄 없음) + 설정 열기, 보내기 비활성", async () => {
    const { props } = await renderPane({ lastProvider: "claude", text: "가" }, NONE);
    const field = composer();
    expect(screen.getByTestId("connChip")).toHaveTextContent("사용할 수 있는 AI 제공자가 없습니다");
    expect(field.queryByRole("alert")).toBeNull();
    expect(send()).toBeDisabled();
    await userEvent.click(field.getByRole("button", { name: "설정 열기" }));
    expect(props.onOpenSettings).toHaveBeenCalledOnce();
  });

  it("첫 확인 전 → 오류 없이 보내기 비활성(고를 연결 없음)", async () => {
    await renderPane({ text: "가" }, null);
    expect(screen.queryByText(/E_NO_PROVIDER/)).toBeNull();
    expect(send()).toBeDisabled();
  });

  it("직접 고른 연결로 보낸다(그 연결의 설정값 choice)", async () => {
    const onSend = vi.fn();
    render(<Harness Pane={await load()} onSend={onSend} lastProvider="claude" />);
    await pickConn("Codex");
    await userEvent.type(screen.getByLabelText("수정 요청"), "가격 강조");
    await userEvent.click(send());
    expect(onSend).toHaveBeenCalledExactlyOnceWith("가격 강조", "codex", { provider: "codex", model: null, effort: null });
  });
});

describe("ChatPane 맞춤법 (F12 일반 항목)", () => {
  it.each([
    ["켬", true, "true"],
    ["끔", false, "false"],
  ])("%s → 입력칸 spellcheck=%s", async (_, spellcheck, attr) => {
    await renderPane({}, withConns({ ...OV, general: { ...OV.general, spellcheck } }));
    expect(screen.getByLabelText("수정 요청")).toHaveAttribute("spellcheck", attr);
  });
});

describe("ChatPane 이미지 안내", () => {
  it("이미지 요소 없음 → 안내 없음", async () => {
    await renderPane();
    expect(screen.queryByTestId("imgNote")).toBeNull();
  });

  it("이미지 요소 있음 → 연결과 무관하게 안내", async () => {
    render(<Harness Pane={await load()} hasImage />);
    expect(screen.getByTestId("imgNote")).toHaveTextContent("이미지는 설명 글로 바꿔 전달됩니다.");
    await pickConn("Codex");
    expect(screen.getByTestId("imgNote")).toBeInTheDocument();
  });
});

describe("ChatPane 기록 (T7.1·T7.3·T7.11 화면)", () => {
  it("빈 기록 → 안내 한 줄", async () => {
    await renderPane();
    expect(within(screen.getByTestId("msgs")).getByText("어디를 고칠까요?")).toBeInTheDocument();
  });

  it("빈 기록 → 안내 아래 예시 요청 버튼, 기록이 있으면 숨김", async () => {
    const { props, view, ChatPane } = await renderPane();
    const group = within(screen.getByTestId("msgs")).getByRole("group", { name: "어디를 고칠까요?" });
    const names = within(group).getAllByRole("button").map((b) => b.textContent);
    expect(names).toEqual(["제목을 더 크게", "가격을 눈에 띄게 강조", "배경과 글자 대비 높이기", "로고를 오른쪽 위로"]);
    view.rerender(<ChatPane {...props} entries={ENTRIES} />);
    expect(screen.queryByRole("group", { name: "어디를 고칠까요?" })).toBeNull();
    expect(screen.queryByRole("button", { name: "제목을 더 크게" })).toBeNull();
  });

  it("예시 요청 → 입력칸에 채우고 포커스, 보내지 않음", async () => {
    const onSend = vi.fn();
    render(<Harness Pane={await load()} onSend={onSend} />);
    await userEvent.click(screen.getByRole("button", { name: "로고를 오른쪽 위로" }));
    expect(screen.getByLabelText("수정 요청")).toHaveValue("로고를 오른쪽 위로");
    expect(screen.getByLabelText("수정 요청")).toHaveFocus();
    expect(onSend).not.toHaveBeenCalled();
  });

  it("작업 중 → 예시 요청 버튼 끔", async () => {
    await renderPane({ busy: true });
    expect(screen.getByRole("button", { name: "제목을 더 크게" })).toBeDisabled();
  });

  it("기록 영역은 키보드로 포커스 가능, 이름은 대화 칸 제목", async () => {
    await renderPane({ entries: ENTRIES });
    const log = screen.getByRole("log", { name: "AI 대화" });
    expect(log).toHaveAttribute("tabindex", "0");
    log.focus();
    expect(log).toHaveFocus();
  });

  it("성공·실패·취소·적용 안 함 줄", async () => {
    await renderPane({ entries: ENTRIES });
    const lines = within(screen.getByTestId("msgs"))
      .getAllByRole("paragraph")
      .map((p) => p.textContent);
    expect(lines).toEqual([
      "제목 더 크게, 가격은 빨간색",
      "Claude: 제목 72→96px, 가격 색 #E60012",
      "배경을 더 밝게",
      "Codex: E_TIMEOUT: Codex 응답이 180초 안에 오지 않았습니다",
      "로고 오른쪽으로",
      "Claude: E_CANCELLED: 취소했습니다",
      "가격 더 크게",
      "Claude: 적용 안 함",
    ]);
    expect(screen.queryByText("어디를 고칠까요?")).toBeNull();
  });
});
