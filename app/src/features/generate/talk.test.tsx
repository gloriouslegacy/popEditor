import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { assets, fonts, jobs, presets, settings, templates, type JobEvent, type ProviderRef } from "../../ipc";
import { makeOverview, subConn, subConns } from "../../ipc/overview.testkit";
import { loadAiOverview } from "../settings";
import { GenerateScreen } from "./index";

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  presets: { list: vi.fn() },
  templates: { list: vi.fn() },
  fonts: { list: vi.fn(), layout: vi.fn() },
  assets: { import: vi.fn(), retainTmp: vi.fn() },
  jobs: { generate: vi.fn(), cancel: vi.fn() },
  settings: { get: vi.fn() },
  log: { error: vi.fn(), warn: vi.fn(), info: vi.fn() },
}));
vi.mock("../settings", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../settings")>()),
  refreshUsageOf: vi.fn(),
}));

const PRESETS: presets.PresetSummary[] = [{ id: "p1", name: "본관 1F 세로 DID", w: 1080, h: 1920, orientation: "portrait" }];
const CLAUDE: ProviderRef = { id: "claude", name: "Claude" };
const VARIANT = { design: { v: 1, canvas: { w: 100, h: 100, background: "#FFFFFF" }, elements: [] }, templateId: "t", templateName: "기본", warnings: [], imageAsText: false };
const user = userEvent.setup();
const generateMock = vi.mocked(jobs.generate);

beforeEach(async () => {
  vi.clearAllMocks();
  vi.mocked(settings.get).mockResolvedValue(makeOverview({ ...subConns(subConn("claude")), default: "claude" }));
  await loadAiOverview();
  vi.mocked(presets.list).mockResolvedValue(PRESETS);
  vi.mocked(templates.list).mockResolvedValue([]);
  vi.mocked(fonts.list).mockResolvedValue([]);
  vi.mocked(assets.retainTmp).mockResolvedValue(null);
  generateMock.mockResolvedValue({ jobId: "j1", unsubscribe: vi.fn() });
  vi.mocked(jobs.cancel).mockResolvedValue(null);
});

const emit = (ev: JobEvent) => act(() => generateMock.mock.lastCall![1](ev));
const talk = () => screen.getByTestId("talk");
const lines = () => within(talk()).getAllByRole("paragraph").map((p) => p.textContent);
const done = (n: number) => ({ type: "done", requested: 3, provider: CLAUDE, preset: { brand: { logos: [] } }, designs: Array(n).fill(VARIANT) }) as unknown as JobEvent;

async function send(prompt = "  봄 세일 포스터  ") {
  const view = render(<GenerateScreen title="시안 생성" navigate={vi.fn()} />);
  await screen.findByRole("option", { name: "본관 1F 세로 DID, 1080×1920" });
  await user.type(screen.getByLabelText("프롬프트"), prompt);
  await user.click(screen.getByRole("button", { name: "시안 만들기" }));
  await waitFor(() => expect(generateMock).toHaveBeenCalled());
  emit({ type: "started", jobId: "j1", provider: CLAUDE, stepped: false });
  return view;
}

describe("T21.2 시안 생성 AI 패널 대화 줄", () => {
  it("보내기 전에는 소개·제안만 있고 대화 줄은 없다", async () => {
    render(<GenerateScreen title="시안 생성" navigate={vi.fn()} />);
    await screen.findByRole("option", { name: "본관 1F 세로 DID, 1080×1920" });
    expect(screen.getByText("AI로 시안 만들기")).toBeInTheDocument();
    expect(screen.getByTestId("sugg")).toBeInTheDocument();
    expect(screen.queryByTestId("talk")).toBeNull();
  });

  it("보내면 소개·제안 대신 보낸 프롬프트(앞뒤 공백 뺌)와 진행 줄", async () => {
    await send();
    expect(screen.queryByText("AI로 시안 만들기")).toBeNull();
    expect(screen.queryByTestId("sugg")).toBeNull();
    expect(lines()).toEqual(["봄 세일 포스터", "Claude시안을 만들고 있습니다."]);
    expect(within(talk()).getByText("Claude").tagName).toBe("SMALL");
  });

  it("성공하면 n개 답", async () => {
    await send();
    emit(done(2));
    expect(lines()).toEqual(["봄 세일 포스터", "Claude시안 2개를 만들었습니다. 오른쪽에서 편집할 시안을 고르세요."]);
  });

  it("0안 결과는 실패 답", async () => {
    await send();
    emit(done(0));
    expect(lines()[1]).toBe("Claude시안을 만들지 못했습니다. 오른쪽에서 이유를 확인하세요.");
  });

  it("실패하면 실패 답, 다시 시도하면 같은 프롬프트 아래 진행 줄", async () => {
    await send();
    emit({ type: "failed", error: { code: "E_TIMEOUT", message: "x", params: { provider: "Claude" } }, retryOther: null });
    expect(lines()).toEqual(["봄 세일 포스터", "Claude시안을 만들지 못했습니다. 오른쪽에서 이유를 확인하세요."]);
    await user.click(within(screen.getByTestId("fail")).getByRole("button", { name: "다시 시도" }));
    expect(lines()).toEqual(["봄 세일 포스터", "시안을 만들고 있습니다."]);
  });

  it("취소하면 취소 답, 소개는 돌아오지 않는다", async () => {
    await send();
    emit({ type: "cancelled" });
    expect(lines()).toEqual(["봄 세일 포스터", "취소했습니다"]);
    expect(screen.queryByTestId("sugg")).toBeNull();
  });

  it("다시 보내면 앞 대화를 새 프롬프트로 바꾼다", async () => {
    await send("첫 요청");
    emit(done(1));
    const box = screen.getByLabelText("프롬프트");
    await user.clear(box);
    await user.type(box, "둘째 요청");
    await user.click(screen.getByRole("button", { name: "시안 만들기" }));
    expect(lines()).toEqual(["둘째 요청", "시안을 만들고 있습니다."]);
  });

  it("화면을 떠났다 돌아오면 대화 줄이 비고 소개가 보인다", async () => {
    const { unmount } = await send();
    emit(done(1));
    unmount();
    render(<GenerateScreen title="시안 생성" navigate={vi.fn()} />);
    await screen.findByRole("option", { name: "본관 1F 세로 DID, 1080×1920" });
    expect(screen.queryByTestId("talk")).toBeNull();
    expect(screen.getByTestId("sugg")).toBeInTheDocument();
  });
});
