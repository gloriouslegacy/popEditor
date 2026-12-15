// T15.7·T15.8(대화 수정 입력칸): `/`·`$` 팝업(입력칸 위) → 칩 → 요청 skills, 합계 초과 안내·설정 열기(스킬 절), 칩 수명(결과면 비움·실패/취소면 남김·재시도는 같은 칩).
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { limits, type Design, type Preset } from "../../domain";
import type { jobs, skills } from "../../ipc";
import { makeOverview, subConn, subConns } from "../../ipc/overview.testkit";

const m = vi.hoisted(() => ({
  settings: { get: vi.fn() },
  jobs: { edit: vi.fn(), cancel: vi.fn() },
  projects: { recordEdit: vi.fn() },
  skills: { list: vi.fn() },
}));

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  ...m,
  log: { error: vi.fn(), warn: vi.fn(), info: vi.fn() },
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
  row("sale-copy", "세일 문구", { where: ["generate"] }),
  row("price-check", "가격 표기 점검", { where: ["edit"] }),
  row("brand-tone", "우리 매장 말투"),
  row("big-guide", "큰 안내서", { bodyBytes: limits.skillsRequestMaxBytes + 1 }),
];
const OV = makeOverview(subConns(subConn("claude"), subConn("codex")));
const CLAUDE = { id: "claude", name: "Claude" };
const DESIGN: Design = { v: 1, canvas: { w: 100, h: 100, background: "#FFFFFF" }, elements: [] };
const editMock = m.jobs.edit;
const user = userEvent.setup();
const openSkills = vi.fn();

beforeEach(() => {
  vi.clearAllMocks();
  m.settings.get.mockResolvedValue(OV);
  m.skills.list.mockResolvedValue(ROWS);
  m.projects.recordEdit.mockResolvedValue(null);
  editMock.mockResolvedValue({ jobId: "j1", unsubscribe: vi.fn() });
  m.jobs.cancel.mockResolvedValue(null);
});

/** 실제 useEditJob 에 이은 대화 칸(ChatColumn 과 같은 연결). 스킬·개요 저장소는 모듈 단위라 시험마다 새로 불러온다. */
async function setup() {
  vi.resetModules();
  const settings = await import("../settings");
  const { ChatPane } = await import("./ChatPane");
  const { useEditJob } = await import("./useEditJob");
  await settings.loadAiOverview();
  function Wired() {
    const job = useEditJob({ projectId: "p1", preset: {} as Preset, design: DESIGN, rev: 0, selected: null, onApply: vi.fn() });
    return (
      <ChatPane
        entries={[]}
        lastProvider={null}
        hasImage={false}
        text={job.text}
        onText={job.setText}
        chips={job.chips}
        onChips={job.setChips}
        busy={job.busy}
        elapsed={job.elapsed}
        fail={job.fail}
        onSend={job.send}
        onCancel={job.cancel}
        onRetry={job.retry}
        onOpenSettings={vi.fn()}
        onOpenSkills={openSkills}
      />
    );
  }
  render(<Wired />);
  await waitFor(() => expect(m.skills.list).toHaveBeenCalled());
}

const field = () => screen.getByRole("combobox", { name: "수정 요청" });
const sendBtn = () => screen.getByRole("button", { name: "보내기" });
const chipList = () => screen.queryByRole("list", { name: "고른 스킬" });
const sent = (): jobs.EditRequest => editMock.mock.lastCall![0];
const emit = (ev: jobs.EditEvent) => act(() => editMock.mock.lastCall![1](ev));

/** `/검색어` → Enter 로 첫 후보를 칩으로. */
async function pickChip(query: string) {
  await user.type(field(), `/${query}`);
  await screen.findByRole("listbox");
  await user.keyboard("{Enter}");
}

async function sendWithChip() {
  await setup();
  await pickChip("price");
  await user.type(field(), "가격 크게");
  await user.click(sendBtn());
  await waitFor(() => expect(editMock).toHaveBeenCalled());
  emit({ type: "started", jobId: "j1", provider: CLAUDE, stepped: false });
}

describe("T15.8(대화 수정) 팝업·칩", () => {
  it("맨 앞 $ → 입력칸 위 팝업(수정에 쓰는 스킬만), 고르면 칩·친 글자 지움, 요청 skills 에 칩 이름", async () => {
    await setup();
    await user.type(field(), "$");
    const list = await screen.findByRole("listbox");
    expect(field()).toHaveAttribute("aria-controls", list.id);
    expect(field()).toHaveAttribute("aria-activedescendant", `${list.id}-0`);
    expect(field().compareDocumentPosition(list) & Node.DOCUMENT_POSITION_PRECEDING).toBeTruthy();
    expect(within(list).getAllByRole("option").map((o) => o.textContent)).toEqual([
      "가격 표기 점검price-check",
      "우리 매장 말투brand-tone",
      "큰 안내서big-guide",
    ]);
    await user.keyboard("{Backspace}");
    await pickChip("brand");
    expect(field()).toHaveValue("");
    expect(within(chipList()!).getByText("우리 매장 말투")).toBeInTheDocument();
    await user.type(field(), "가격 크게");
    await user.click(sendBtn());
    await waitFor(() => expect(editMock).toHaveBeenCalled());
    expect(sent()).toMatchObject({ message: "가격 크게", provider: "claude", skills: ["brand-tone"] });
  });

  it("칩이 없으면 요청에 skills 칸이 없다(기존 요청 모양)", async () => {
    await setup();
    await user.type(field(), "가격 크게");
    await user.click(sendBtn());
    await waitFor(() => expect(editMock).toHaveBeenCalled());
    expect(sent()).not.toHaveProperty("skills");
  });

  it("입력칸을 떠나면 팝업을 닫고, 칩 × 뒤 포커스는 입력칸", async () => {
    await setup();
    await user.type(field(), "/");
    expect(screen.getByRole("listbox")).toBeInTheDocument();
    await user.tab();
    expect(screen.queryByRole("listbox")).toBeNull();
    await user.clear(field());
    await pickChip("price");
    await user.click(within(chipList()!).getByRole("button", { name: "가격 표기 점검 빼기" }));
    expect(chipList()).toBeNull();
    expect(field()).toHaveFocus();
  });
});

describe("T15.7(대화 수정) 합계 초과", () => {
  it("합계가 상한을 넘으면 보내기를 막고 입력칸 아래 안내 + 설정 열기(스킬 절)", async () => {
    await setup();
    await pickChip("big");
    const text = `E_SKILL_TOTAL: 스킬 본문 합계가 ${limits.skillsRequestMaxBytes >> 10}KB 를 넘습니다. 스킬을 끄거나 고른 스킬을 빼세요`;
    const alert = screen.getByText(text).closest("[role=alert]") as HTMLElement;
    await user.type(field(), "가격 크게");
    expect(sendBtn()).toBeDisabled();
    await user.click(sendBtn());
    expect(editMock).not.toHaveBeenCalled();
    await user.click(within(alert).getByRole("button", { name: "설정 열기" }));
    expect(openSkills).toHaveBeenCalledOnce();
    await user.click(within(chipList()!).getByRole("button", { name: "큰 안내서 빼기" }));
    expect(alert).not.toBeInTheDocument();
    expect(sendBtn()).toBeEnabled();
  });
});

describe("T15.8(대화 수정) 칩 수명", () => {
  it("결과(edited)가 오면 칩을 문장과 함께 비운다", async () => {
    await sendWithChip();
    emit({ type: "edited", provider: CLAUDE, design: DESIGN, changes: [], skipped: 0 });
    await waitFor(() => expect(chipList()).toBeNull());
    expect(field()).toHaveValue("");
  });

  it("실패면 칩을 남기고, 다시 시도·다른 제공자로 재시도는 같은 칩으로 보낸다", async () => {
    await sendWithChip();
    emit({ type: "failed", error: { code: "E_TIMEOUT", message: "x", params: { provider: "Claude" } }, retryOther: { id: "codex", name: "Codex" } });
    expect(within(chipList()!).getByText("가격 표기 점검")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "다시 시도" }));
    expect(editMock).toHaveBeenCalledTimes(2);
    expect(sent()).toMatchObject({ provider: "claude", skills: ["price-check"] });
    emit({ type: "failed", error: { code: "E_TIMEOUT", message: "x", params: { provider: "Claude" } }, retryOther: { id: "codex", name: "Codex" } });
    await user.click(screen.getByRole("button", { name: /^다른 제공자로 재시도/ }));
    expect(editMock).toHaveBeenCalledTimes(3);
    expect(sent()).toMatchObject({ provider: "codex", skills: ["price-check"] });
  });

  it("취소면 칩과 문장을 남긴다", async () => {
    await sendWithChip();
    emit({ type: "cancelled" });
    expect(within(chipList()!).getByText("가격 표기 점검")).toBeInTheDocument();
    expect(field()).toHaveValue("가격 크게");
  });
});
