import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Design, Preset, ProjectMeta } from "../../domain";
import { jobs, projects, type AiOverview, type ProviderRowDto } from "../../ipc";
import { ChatPane } from "./ChatPane";
import { useEditJob } from "./useEditJob";

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  jobs: { edit: vi.fn(), cancel: vi.fn() },
  projects: { recordEdit: vi.fn() },
  log: { error: vi.fn(), warn: vi.fn(), info: vi.fn() },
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

// Claude: 설정 모델·강도 있음. Codex: 모델·강도 목록 없음(강도 미지원). Gemini: 로그인 안 됨.
const OV: AiOverview = {
  rows: [
    row("claude", "Claude", { choice: { model: "sonnet", effort: "medium", models: ["sonnet", "opus"], efforts: ["low", "medium", "high"] } }),
    row("codex", "ChatGPT/Codex"),
    row("agy", "Gemini/Antigravity", { login: "loggedOut", unusableReason: "loggedOut", dot: "gray" }),
  ],
  order: ["claude", "codex", "agy"],
  usage: { subUsage: true, usageDisplay: "used", usageFormat: "compact", usageHidden: [] },
  badge: "provider",
  defaultProvider: "claude",
  conns: [],
  modelsFailed: [],
};
const NONE: AiOverview = { ...OV, rows: OV.rows.map((r) => ({ ...r, unusableReason: "notInstalled" })), badge: "none", defaultProvider: null };
const DESIGN: Design = { v: 1, canvas: { w: 100, h: 100, background: "#FFFFFF" }, elements: [] };
const editMock = vi.mocked(jobs.edit);

type Props = Parameters<typeof ChatPane>[0];

function renderPane(over: Partial<Props> = {}) {
  const props: Props = {
    entries: [],
    overview: OV,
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
  return { props, view: render(<ChatPane {...props} />) };
}

/** 실제 useEditJob 에 이은 대화 칸(ChatColumn 과 같은 연결) — jobs.edit 요청을 본다. */
function Wired() {
  const job = useEditJob({ projectId: "p1", preset: {} as Preset, design: DESIGN, rev: 0, selected: null, onApply: vi.fn() });
  return (
    <ChatPane
      entries={[]}
      overview={OV}
      lastProvider={null}
      hasImage={false}
      text={job.text}
      onText={job.setText}
      busy={job.busy}
      elapsed={job.elapsed}
      fail={job.fail}
      onSend={job.send}
      onCancel={job.cancel}
      onRetry={job.retry}
      onOpenSettings={vi.fn()}
    />
  );
}

const chip = () => screen.getByTestId<HTMLButtonElement>("modelChip");
const dialog = () => screen.queryByRole("dialog", { name: "AI 제공자·모델 선택" });
const pick = (testId: string) => within(dialog()!).getByTestId<HTMLSelectElement>(testId);

async function typeAndSend(text: string) {
  await userEvent.type(screen.getByLabelText("수정 요청"), text);
  await userEvent.click(screen.getByRole("button", { name: "보내기" }));
}

beforeEach(() => {
  vi.clearAllMocks();
  editMock.mockResolvedValue({ jobId: "j1", unsubscribe: vi.fn() });
  vi.mocked(jobs.cancel).mockResolvedValue(null);
  vi.mocked(projects.recordEdit).mockResolvedValue({ id: "p1" } as ProjectMeta);
});

describe("모델 칩 글자 (T7.9 기본값)", () => {
  it.each([
    ["마지막 사용 제공자가 사용 가능 → 그것, 모델 없으면 CLI 기본값", "codex", "ChatGPT/Codex · CLI 기본값"],
    ["마지막 사용 제공자 사용 불가 → F2 기본 + 설정 모델", "agy", "Claude · sonnet"],
    ["마지막 사용 없음 → F2 기본 + 설정 모델", null, "Claude · sonnet"],
  ])("%s", (_, last, text) => {
    renderPane({ lastProvider: last });
    expect(chip()).toHaveTextContent(text);
    expect(chip()).toHaveAttribute("aria-haspopup", "dialog");
  });

  it("첫 확인 전 → 확인 중", () => {
    renderPane({ overview: null });
    expect(chip()).toHaveTextContent("AI: 확인 중");
  });

  it("사용 가능한 제공자 없음 → 없음 + E_NO_PROVIDER 와 설정 열기", () => {
    renderPane({ overview: NONE });
    expect(chip()).toHaveTextContent("AI: 없음");
    expect(chip()).toHaveAccessibleDescription(/^E_NO_PROVIDER: /);
    expect(within(screen.getByTestId("composer")).getByRole("button", { name: "설정 열기" })).toBeInTheDocument();
  });
});

describe("모델 칩 팝업", () => {
  it("열면 첫 항목(제공자) 포커스, 사용 불가 제공자는 상태와 함께 비활성", async () => {
    renderPane();
    await userEvent.click(chip());
    expect(chip()).toHaveAttribute("aria-expanded", "true");
    expect(pick("prov")).toHaveFocus();
    const agy = within(pick("prov")).getByRole("option", { name: "Gemini/Antigravity (로그인 안 됨)" });
    expect(agy).toBeDisabled();
    expect(pick("model")).toHaveValue("sonnet");
    expect(pick("effort")).toHaveValue("medium");
  });

  it("강도 목록이 비면 강도 칸 끔(지원 안 함)", async () => {
    renderPane({ lastProvider: "codex" });
    await userEvent.click(chip());
    expect(pick("effort")).toBeDisabled();
    expect(pick("effort")).toHaveDisplayValue("지원 안 함");
    expect(pick("model")).toBeEnabled();
  });

  it("Esc → 닫히고 칩으로 포커스", async () => {
    renderPane();
    await userEvent.click(chip());
    await userEvent.keyboard("{Escape}");
    expect(dialog()).toBeNull();
    expect(chip()).toHaveFocus();
    expect(chip()).toHaveAttribute("aria-expanded", "false");
  });

  it("바깥 클릭 → 닫히고 칩으로 포커스(포커스 받는 칸을 눌렀으면 그 칸)", async () => {
    renderPane();
    await userEvent.click(chip());
    await userEvent.click(screen.getByRole("heading", { name: "AI 대화" }));
    expect(dialog()).toBeNull();
    expect(chip()).toHaveFocus();
    await userEvent.click(chip());
    await userEvent.click(screen.getByLabelText("수정 요청"));
    expect(dialog()).toBeNull();
    expect(screen.getByLabelText("수정 요청")).toHaveFocus();
  });

  it("키보드만으로 열고 고르고 닫는다", async () => {
    renderPane();
    chip().focus();
    await userEvent.keyboard("{Enter}");
    expect(pick("prov")).toHaveFocus();
    await userEvent.tab();
    expect(pick("model")).toHaveFocus();
    await userEvent.selectOptions(pick("model"), "opus");
    await userEvent.keyboard("{Escape}");
    expect(chip()).toHaveTextContent("Claude · opus");
    expect(chip()).toHaveFocus();
  });

  it("작업 중 → 칩 끔", () => {
    renderPane({ busy: true });
    expect(chip()).toBeDisabled();
  });

  it("열린 채 작업 중이 되면 닫히고, 작업이 끝나도 다시 열리지 않는다", async () => {
    const { props, view } = renderPane();
    await userEvent.click(chip());
    view.rerender(<ChatPane {...props} busy />);
    expect(dialog()).toBeNull();
    view.rerender(<ChatPane {...props} busy={false} />);
    expect(dialog()).toBeNull();
    expect(chip()).toHaveAttribute("aria-expanded", "false");
  });

  it("칩에 포커스가 있어도 Esc → 닫힘", async () => {
    renderPane();
    await userEvent.click(chip());
    chip().focus();
    await userEvent.keyboard("{Escape}");
    expect(dialog()).toBeNull();
    expect(chip()).toHaveFocus();
  });

  it("칩 접근성 이름 = 팝업 이름 + 칩 글자", () => {
    renderPane();
    expect(chip()).toHaveAccessibleName("AI 제공자·모델 선택: Claude · sonnet");
  });
});

describe("모델 칩 → jobs.edit choice", () => {
  it("안 바꾸면 choice 없음(그 제공자 설정값)", async () => {
    render(<Wired />);
    await typeAndSend("제목 크게");
    expect(editMock).toHaveBeenCalledOnce();
    expect(editMock.mock.lastCall![0]).toMatchObject({ provider: "claude", message: "제목 크게" });
    expect(editMock.mock.lastCall![0]).not.toHaveProperty("choice");
  });

  it("모델·강도를 바꾸면 이번 요청에 choice, 작업 중 칩 끔, 다시 시도도 같은 choice", async () => {
    render(<Wired />);
    await userEvent.click(chip());
    await userEvent.selectOptions(pick("model"), "opus");
    await userEvent.selectOptions(pick("effort"), "high");
    await typeAndSend("제목 크게");
    const choice = { provider: "claude", model: "opus", effort: "high" };
    expect(editMock.mock.lastCall![0]).toMatchObject({ provider: "claude", choice });
    expect(chip()).toBeDisabled();
    const onEvent = editMock.mock.lastCall![1];
    act(() => onEvent({ type: "started", jobId: "j1", provider: { id: "claude", name: "Claude" }, stepped: false }));
    act(() => onEvent({ type: "failed", error: { code: "E_TIMEOUT", message: "x", params: {} }, retryOther: null }));
    await userEvent.click(screen.getByRole("button", { name: "다시 시도" }));
    expect(editMock).toHaveBeenCalledTimes(2);
    expect(editMock.mock.lastCall![0]).toMatchObject({ provider: "claude", choice });
  });

  it("제공자를 바꾸면 고친 모델은 버리고 choice 없음", async () => {
    render(<Wired />);
    await userEvent.click(chip());
    await userEvent.selectOptions(pick("model"), "opus");
    await userEvent.selectOptions(pick("prov"), "codex");
    expect(chip()).toHaveTextContent("ChatGPT/Codex · CLI 기본값");
    await typeAndSend("가격 강조");
    expect(editMock.mock.lastCall![0]).toMatchObject({ provider: "codex" });
    expect(editMock.mock.lastCall![0]).not.toHaveProperty("choice");
  });

  it("개요 갱신으로 기본 제공자가 바뀌면 고친 모델은 버리고 choice 없음", async () => {
    const onSend = vi.fn();
    const { props, view } = renderPane({ text: "가격 강조", onSend });
    await userEvent.click(chip());
    await userEvent.selectOptions(pick("model"), "opus");
    await userEvent.keyboard("{Escape}");
    expect(chip()).toHaveTextContent("Claude · opus");
    view.rerender(<ChatPane {...props} overview={{ ...OV, defaultProvider: "codex" }} />);
    expect(chip()).toHaveTextContent("ChatGPT/Codex · CLI 기본값");
    await userEvent.click(screen.getByRole("button", { name: "보내기" }));
    expect(onSend).toHaveBeenCalledExactlyOnceWith("가격 강조", "codex", null);
  });
});

describe("예시 요청 → jobs.edit", () => {
  it("누르면 입력칸을 채우고(있던 글은 덮어씀) 포커스만, 보내지 않음", async () => {
    render(<Wired />);
    await userEvent.type(screen.getByLabelText("수정 요청"), "이전 글");
    await userEvent.click(screen.getByRole("button", { name: "가격을 눈에 띄게 강조" }));
    expect(screen.getByLabelText("수정 요청")).toHaveValue("가격을 눈에 띄게 강조");
    expect(screen.getByLabelText("수정 요청")).toHaveFocus();
    expect(editMock).not.toHaveBeenCalled();
  });
});
