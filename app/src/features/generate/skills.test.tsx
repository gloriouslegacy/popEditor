// T15.7·T15.8(생성 화면): `/`·`$` 팝업 → 칩 → 요청 skills, 합계 초과 안내·설정 열기(스킬 절), 칩 수명(결과면 비움·실패/취소면 남김·재시도는 같은 칩).
import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { limits } from "../../domain";
import { assets, fonts, jobs, presets, settings, skills, templates, type JobEvent, type ProviderRef } from "../../ipc";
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
  skills: { list: vi.fn() },
  settings: { get: vi.fn() },
  log: { error: vi.fn(), warn: vi.fn(), info: vi.fn() },
}));
vi.mock("../settings", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../settings")>()),
  refreshUsageOf: vi.fn(),
}));

const row = (name: string, title: string, over: Partial<skills.SkillRow> = {}): skills.SkillRow => ({
  name,
  title,
  description: "",
  when: "manual",
  where: ["generate", "edit"],
  enabled: true,
  builtin: false,
  bodyBytes: 10,
  ...over,
});
const ROWS = [
  row("sale-copy", "세일 문구"),
  row("brand-tone", "우리 매장 말투"),
  row("price-check", "가격 표기 점검", { where: ["edit"] }),
  row("big-guide", "큰 안내서", { bodyBytes: limits.skillsRequestMaxBytes + 1 }),
];
const CLAUDE: ProviderRef = { id: "claude", name: "Claude" };
const user = userEvent.setup({ applyAccept: false });
const openSettings = vi.fn();
const generateMock = vi.mocked(jobs.generate);

beforeEach(async () => {
  vi.clearAllMocks();
  vi.mocked(settings.get).mockResolvedValue(makeOverview({ ...subConns(subConn("claude")), default: "claude" }));
  await loadAiOverview();
  vi.mocked(presets.list).mockResolvedValue([{ id: "p1", name: "본관 1F 세로 DID", w: 1080, h: 1920, orientation: "portrait" }]);
  vi.mocked(templates.list).mockResolvedValue([]);
  vi.mocked(fonts.list).mockResolvedValue([]);
  vi.mocked(assets.retainTmp).mockResolvedValue(null);
  vi.mocked(skills.list).mockResolvedValue(ROWS);
  generateMock.mockResolvedValue({ jobId: "j1", unsubscribe: vi.fn() });
  vi.mocked(jobs.cancel).mockResolvedValue(null);
});

const prompt = () => screen.getByRole("combobox", { name: "프롬프트" });
const go = () => screen.getByRole("button", { name: "시안 만들기" });
const chipList = () => screen.queryByRole("list", { name: "고른 스킬" });
const sent = () => generateMock.mock.lastCall![0];
const emit = (ev: JobEvent) => act(() => generateMock.mock.lastCall![1](ev));
const DONE = { type: "done", requested: 1, provider: CLAUDE, preset: {}, designs: [] } as unknown as JobEvent;

async function setup() {
  render(<GenerateScreen title="시안 생성" navigate={vi.fn()} openSettings={openSettings} />);
  await screen.findByRole("option", { name: "본관 1F 세로 DID, 1080×1920" });
}

/** `/검색어` → Enter 로 첫 후보를 칩으로. */
async function pickChip(query: string) {
  await user.type(prompt(), `/${query}`);
  await screen.findByRole("listbox");
  await user.keyboard("{Enter}");
}

async function submitWithChip() {
  await setup();
  await pickChip("sale");
  await user.type(prompt(), "봄 세일");
  await user.click(go());
  await waitFor(() => expect(generateMock).toHaveBeenCalled());
}

describe("T15.8(생성 화면) 팝업·칩", () => {
  it("입력칸 맨 앞 / → 입력칸 위 팝업(입력 카드가 패널 맨 아래, 생성에 쓰는 스킬만), 고르면 칩·친 글자 지움, 요청 skills 에 칩 이름", async () => {
    await setup();
    await user.type(prompt(), "$");
    const list = await screen.findByRole("listbox");
    expect(prompt()).toHaveAttribute("aria-controls", list.id);
    expect(prompt().compareDocumentPosition(list) & Node.DOCUMENT_POSITION_PRECEDING).toBeTruthy();
    expect(within(list).getAllByRole("option").map((o) => o.textContent)).toEqual([
      "세일 문구",
      "우리 매장 말투",
      "큰 안내서",
    ]);
    await user.keyboard("{Backspace}");
    await pickChip("brand");
    expect(prompt()).toHaveValue("");
    expect(within(chipList()!).getByText("우리 매장 말투")).toBeInTheDocument();
    await user.type(prompt(), "봄 세일");
    await user.click(go());
    await waitFor(() => expect(generateMock).toHaveBeenCalled());
    expect(sent().skills).toEqual(["brand-tone"]);
    expect(sent().prompt).toBe("봄 세일");
  });

  it("칩이 없으면 요청에 skills 칸이 없다(기존 요청 모양)", async () => {
    await setup();
    await user.type(prompt(), "봄 세일");
    await user.click(go());
    await waitFor(() => expect(generateMock).toHaveBeenCalled());
    expect(sent()).not.toHaveProperty("skills");
  });

  it("입력칸을 떠나면 팝업을 닫고, 칩 × 뒤 포커스는 입력칸", async () => {
    await setup();
    await user.type(prompt(), "/");
    expect(screen.getByRole("listbox")).toBeInTheDocument();
    await user.tab();
    expect(screen.queryByRole("listbox")).toBeNull();
    await user.clear(prompt());
    await pickChip("sale");
    await user.click(within(chipList()!).getByRole("button", { name: "세일 문구 빼기" }));
    expect(chipList()).toBeNull();
    expect(prompt()).toHaveFocus();
  });
});

describe("T15.7(생성 화면) 합계 초과", () => {
  it("합계가 상한을 넘으면 만들기를 막고 입력칸 아래 안내 + 설정 열기(스킬 절)", async () => {
    await setup();
    await pickChip("big");
    const alert = screen.getByText(`E_SKILL_TOTAL: 스킬 본문 합계가 ${limits.skillsRequestMaxBytes >> 10}KB 를 넘습니다. 스킬을 끄거나 고른 스킬을 빼세요`).closest("[role=alert]") as HTMLElement;
    await user.type(prompt(), "봄 세일");
    expect(go()).toBeDisabled();
    await user.click(within(alert).getByRole("button", { name: "설정 열기" }));
    expect(openSettings).toHaveBeenCalledWith("skills");
    await user.click(within(chipList()!).getByRole("button", { name: "큰 안내서 빼기" }));
    expect(alert).not.toBeInTheDocument();
    expect(go()).toBeEnabled();
  });
});

describe("T15.8(생성 화면) 칩 수명", () => {
  it("결과로 끝나면 칩을 비운다(입력 글은 그대로)", async () => {
    await submitWithChip();
    emit({ type: "started", jobId: "j1", provider: CLAUDE, stepped: false });
    emit(DONE);
    expect(chipList()).toBeNull();
    expect(prompt()).toHaveValue("봄 세일");
  });

  it("실패면 칩을 남기고, 다시 시도는 같은 칩으로 보낸다", async () => {
    await submitWithChip();
    emit({ type: "started", jobId: "j1", provider: CLAUDE, stepped: false });
    emit({ type: "failed", error: { code: "E_TIMEOUT", message: "jobs_generate E_TIMEOUT", params: { provider: "Claude" } }, retryOther: null });
    expect(within(chipList()!).getByText("세일 문구")).toBeInTheDocument();
    await user.click(within(screen.getByTestId("fail")).getByRole("button", { name: "다시 시도" }));
    expect(generateMock).toHaveBeenCalledTimes(2);
    expect(sent().skills).toEqual(["sale-copy"]);
  });

  it("취소면 칩을 남긴다", async () => {
    await submitWithChip();
    emit({ type: "cancelled" });
    expect(within(chipList()!).getByText("세일 문구")).toBeInTheDocument();
  });
});
