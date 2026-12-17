// T21.7(편집기 AI 패널 틀·빈 대화 소개)·T21.8(입력 카드 키·멈춤) — 실제 useEditJob 에 이어 jobs.edit 요청을 본다.
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { ChatEntry, Design, Preset } from "../../domain";
import type { skills } from "../../ipc";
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

const ROW: skills.SkillRow = {
  name: "price-check",
  title: "가격 표기 점검",
  description: "",
  when: "manual",
  where: ["edit"],
  enabled: true,
  builtin: false,
  bodyBytes: 10,
};
const OV = makeOverview({ ...subConns(subConn("claude")), default: "claude" });
const DESIGN: Design = { v: 1, canvas: { w: 100, h: 100, background: "#FFFFFF" }, elements: [] };
const ENTRY: ChatEntry = { at: "2026-12-17T10:00:00+09:00", user: "제목 더 크게", provider: { id: "claude", name: "Claude" }, result: "notApplied" };
const editMock = m.jobs.edit;
const user = userEvent.setup();

beforeEach(() => {
  vi.clearAllMocks();
  m.settings.get.mockResolvedValue(OV);
  m.skills.list.mockResolvedValue([ROW]);
  editMock.mockResolvedValue({ jobId: "j1", unsubscribe: vi.fn() });
  m.jobs.cancel.mockResolvedValue(null);
});

async function setup(entries: ChatEntry[] = []) {
  vi.resetModules();
  const settings = await import("../settings");
  const { ChatPane } = await import("./ChatPane");
  const { useEditJob } = await import("./useEditJob");
  await settings.loadAiOverview();
  function Wired() {
    const job = useEditJob({ projectId: "p1", preset: {} as Preset, design: DESIGN, rev: 0, selected: null, onApply: vi.fn() });
    return (
      <ChatPane
        entries={entries}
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
        onCancel={job.state.phase === "running" ? job.cancel : null}
        onRetry={job.retry}
        onOpenSettings={vi.fn()}
        onOpenSkills={vi.fn()}
      />
    );
  }
  render(<Wired />);
  await waitFor(() => expect(m.skills.list).toHaveBeenCalled());
}

const field = () => screen.getByLabelText<HTMLTextAreaElement>("수정 요청");
const foldBtn = () => screen.getByRole("button", { name: /^AI 패널/ });
/** 접기 단추가 가리키는 내용 상자: 첫 자식 = 스크롤 본문, 마지막 자식 = 맨 아래 고정 입력. */
const content = () => document.getElementById(foldBtn().getAttribute("aria-controls")!)!;

describe("AI 패널 틀 (T21.7)", () => {
  it("머리 제목·접기 단추, 본문에 소개, 입력은 맨 아래 칸", async () => {
    await setup();
    expect(screen.getByRole("heading", { level: 2, name: "AI 대화" })).toBeInTheDocument();
    expect(foldBtn()).toHaveAccessibleName("AI 패널 접기");
    expect(foldBtn()).toHaveAttribute("aria-expanded", "true");
    const [body, footer] = [content().firstElementChild!, content().lastElementChild!];
    expect(body).not.toBe(footer);
    expect(within(body as HTMLElement).getByRole("heading", { level: 3, name: "AI로 포스터 다듬기" })).toBeInTheDocument();
    expect(body).toHaveTextContent("고칠 곳을 적거나 바로 물어볼 수 있습니다.요소를 고르면 그 요소부터 고칩니다.");
    expect(footer).toContainElement(field());
    expect(body).not.toContainElement(field());
  });

  it("기록이 있으면 소개 대신 대화가 본문에", async () => {
    await setup([ENTRY]);
    expect(screen.queryByRole("heading", { level: 3 })).toBeNull();
    expect(content().firstElementChild).toContainElement(screen.getByRole("log", { name: "AI 대화" }));
  });

  it("접으면 내용을 숨기고 펼치면 쓴 글이 남아 있다", async () => {
    await setup();
    await user.type(field(), "가격 강조");
    await user.click(foldBtn());
    expect(foldBtn()).toHaveAccessibleName("AI 패널 펼치기");
    expect(foldBtn()).toHaveAttribute("aria-expanded", "false");
    expect(content()).not.toBeVisible();
    await user.click(foldBtn());
    expect(content()).toBeVisible();
    expect(field()).toHaveValue("가격 강조");
  });

  it("제안 3개 → 누르면 입력칸을 채우고 포커스만, jobs.edit 0회", async () => {
    await setup();
    const group = screen.getByRole("group", { name: "AI로 포스터 다듬기" });
    const names = within(group).getAllByRole("button").map((b) => b.textContent);
    expect(names).toEqual(["제목을 더 크게", "가격을 눈에 띄게 강조", "배경과 글자 대비 높이기"]);
    await user.click(within(group).getByRole("button", { name: "배경과 글자 대비 높이기" }));
    expect(field()).toHaveValue("배경과 글자 대비 높이기");
    expect(field()).toHaveFocus();
    expect(editMock).not.toHaveBeenCalled();
  });

  it("`/ 스킬 불러오기` → 입력칸에 `/` 와 스킬 팝업, 보내지 않음", async () => {
    await setup();
    await user.click(screen.getByRole("button", { name: "/ 스킬 불러오기" }));
    expect(field()).toHaveValue("/");
    expect(field()).toHaveFocus();
    expect(await screen.findByRole("listbox")).toHaveTextContent("가격 표기 점검");
    expect(editMock).not.toHaveBeenCalled();
  });
});

describe("입력 카드 (T21.8)", () => {
  it("글자 수 n/1000, 첨부 단추 없음", async () => {
    await setup();
    await user.type(field(), "가격");
    expect(screen.getByText("2/1000")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /첨부|추가/ })).toBeNull();
  });

  it("Enter → 보냄", async () => {
    await setup();
    await user.type(field(), "가격 강조{Enter}");
    expect(editMock).toHaveBeenCalledOnce();
    expect(editMock.mock.lastCall![0]).toMatchObject({ message: "가격 강조" });
  });

  it("Shift+Enter → 줄바꿈, 보내지 않음", async () => {
    await setup();
    await user.type(field(), "가격{Shift>}{Enter}{/Shift}강조");
    expect(field()).toHaveValue("가격\n강조");
    expect(editMock).not.toHaveBeenCalled();
  });

  it("IME 조합 중 Enter 는 무시", async () => {
    await setup();
    await user.type(field(), "가격");
    fireEvent.keyDown(field(), { key: "Enter", isComposing: true });
    fireEvent.keyDown(field(), { key: "Enter", keyCode: 229 });
    expect(editMock).not.toHaveBeenCalled();
  });

  it("작업 중 → 같은 단추가 멈춤(`취소`), 누르면 작업 취소", async () => {
    await setup();
    await user.type(field(), "가격 강조");
    const btn = screen.getByRole("button", { name: "보내기" });
    await user.click(btn);
    await waitFor(() => expect(btn).toHaveAccessibleName("취소"));
    expect(btn).toBeEnabled();
    expect(btn).toHaveFocus();
    await user.click(btn);
    expect(m.jobs.cancel).toHaveBeenCalledExactlyOnceWith("j1");
  });
});
