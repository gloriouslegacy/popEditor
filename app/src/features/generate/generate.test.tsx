import { beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { AppError, presets, settings } from "../../ipc";
import { makeOverview, subConn, subConns } from "../../ipc/overview.testkit";
import { format } from "../../ui/messages";
import { loadAiOverview } from "../settings";
import { GenerateScreen } from "./index";
import { GenerateForm } from "./GenerateForm";
import { countError, promptError } from "./generateDraft";

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  presets: { list: vi.fn() },
  templates: { list: vi.fn().mockResolvedValue([]) },
  fonts: { list: vi.fn().mockResolvedValue([]), layout: vi.fn(() => new Promise(() => {})) },
  settings: { get: vi.fn() },
}));

// 만들기는 기본 AI 가 있어야 켜진다(F22).
beforeAll(async () => {
  vi.mocked(settings.get).mockResolvedValue(makeOverview({ ...subConns(subConn("claude")), default: "claude" }));
  await loadAiOverview();
});

const listMock = vi.mocked(presets.list);
type Summary = presets.PresetSummary;
const PORTRAIT: Summary = { id: "p1", name: "본관 1F 세로 DID", w: 1080, h: 1920, orientation: "portrait" };
const LANDSCAPE: Summary = { id: "p2", name: "에스컬레이터 가로", w: 1920, h: 1080, orientation: "landscape" };

const REQUIRED = "E_REQUIRED: 프롬프트을(를) 입력하세요";
const TOO_LONG = "E_RANGE: 프롬프트은(는) 1~2000 사이여야 합니다";

const go = () => screen.getByRole("button", { name: "시안 만들기" });
const prompt = () => screen.getByLabelText("프롬프트");
/** 내용 있는 alert 의 글자(첨부 칸의 늘 있는 빈 alert 영역은 뺀다). */
const alerts = () => screen.queryAllByRole("alert").flatMap((a) => (a.textContent ? [a.textContent] : []));

/** 화면을 띄우고 프리셋 목록이 들어올 때까지 기다린다. */
async function renderScreen(list: Summary[] = [PORTRAIT, LANDSCAPE]) {
  listMock.mockResolvedValue(list);
  render(<GenerateScreen title="시안 생성" navigate={vi.fn()} />);
  if (list.length) await screen.findByRole("option", { name: "본관 1F 세로 DID, 1080×1920" });
}

beforeEach(() => {
  listMock.mockReset();
});

describe("T5.2 시안 수 0·1·4·5", () => {
  it("1·4 는 받고 0·5 는 E_RANGE", () => {
    expect(countError(1)).toBeNull();
    expect(countError(4)).toBeNull();
    expect(countError(0)).toBe("E_RANGE: 시안 수은(는) 1~4 사이여야 합니다");
    expect(countError(5)).toBe("E_RANGE: 시안 수은(는) 1~4 사이여야 합니다");
  });

  it("버튼은 1~4 만 있고 기본은 3", async () => {
    await renderScreen();
    const buttons = within(screen.getByRole("group", { name: "시안 수" })).getAllByRole("button");
    expect(buttons.map((b) => b.textContent)).toEqual(["1", "2", "3", "4"]);
    expect(buttons.filter((b) => b.getAttribute("aria-pressed") === "true").map((b) => b.textContent)).toEqual(["3"]);
  });
});

describe("프롬프트 즉시 검사", () => {
  it("1·2000자는 받고 빈칸·공백만은 E_REQUIRED, 2001자는 E_RANGE(앞뒤 공백은 세지 않음)", () => {
    expect(promptError("a")).toBeNull();
    expect(promptError(` ${"가".repeat(2000)} `)).toBeNull();
    expect(promptError("")).toBe(REQUIRED);
    expect(promptError("  \n ")).toBe(REQUIRED);
    expect(promptError("가".repeat(2001))).toBe(TOO_LONG);
  });

  it("처음 빈 프롬프트는 오류 없이 버튼만 비활성", async () => {
    await renderScreen();
    expect(go()).toBeDisabled();
    expect(alerts()).toEqual([]);
  });

  it("공백만 넣으면 버튼 비활성 + 칸 옆 E_REQUIRED", async () => {
    await renderScreen();
    await userEvent.type(prompt(), "   ");
    expect(go()).toBeDisabled();
    expect(alerts()).toEqual([REQUIRED]);
    expect(prompt()).toHaveAttribute("aria-invalid", "true");
  });

  it("2000자를 넘으면 바로 오류, 줄이면 사라지고 버튼 활성", async () => {
    await renderScreen();
    await userEvent.click(prompt());
    await userEvent.paste("가".repeat(2001));
    expect(alerts()).toEqual([TOO_LONG]);
    expect(go()).toBeDisabled();
    await userEvent.type(prompt(), "{backspace}");
    expect(alerts()).toEqual([]);
    expect(go()).toBeEnabled();
  });
});

describe("만들기", () => {
  it("고른 프리셋·앞뒤 공백 뺀 프롬프트·시안 수로 제출하고 입력은 그대로", async () => {
    const onSubmit = vi.fn();
    render(<GenerateForm title="시안 생성" presetList={[PORTRAIT, LANDSCAPE]} presetError={null} onSubmit={onSubmit} />);
    await userEvent.selectOptions(screen.getByLabelText("프리셋"), "p2");
    await userEvent.type(prompt(), "  봄 시즌 세일 30%  ");
    await userEvent.click(screen.getByRole("button", { name: "4" }));
    await userEvent.click(go());
    expect(onSubmit.mock.calls).toEqual([[{ presetId: "p2", prompt: "봄 시즌 세일 30%", count: 4, attachments: [], provider: "claude", choice: { provider: "claude", model: null, effort: null } }, []]]);
    expect(prompt()).toHaveValue("  봄 시즌 세일 30%  ");
    expect(screen.getByLabelText("프리셋")).toHaveValue("p2");
  });

  it("처음엔 첫 프리셋을 고른다", async () => {
    await renderScreen();
    expect(screen.getByLabelText("프리셋")).toHaveValue("p1");
  });

  it("프리셋이 없으면 안내하고 버튼 비활성", async () => {
    await renderScreen([]);
    expect(await screen.findByText(format("I_PRESET_EMPTY"))).toBeInTheDocument();
    await userEvent.type(prompt(), "봄 세일");
    expect(screen.getByLabelText("프리셋")).toBeDisabled();
    expect(go()).toBeDisabled();
  });

  it("프리셋 목록을 못 읽으면 칸 아래 오류", async () => {
    listMock.mockRejectedValue(new AppError("E_DATA_DIR", "presets_list E_DATA_DIR", { path: "/data" }));
    render(<GenerateScreen title="시안 생성" navigate={vi.fn()} />);
    expect(await screen.findByText(/^E_DATA_DIR: \/data를 만들 수 없습니다/)).toHaveAttribute("role", "alert");
    expect(go()).toBeDisabled();
  });
});

it("오른쪽은 준비 안내", async () => {
  await renderScreen();
  expect(screen.getByText("시안을 만들 준비가 되었습니다.")).toHaveAttribute("role", "status");
  expect(screen.getByRole("heading", { name: "시안 생성" })).toBeInTheDocument();
});
