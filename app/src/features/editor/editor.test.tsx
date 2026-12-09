import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import basic from "../../../shared/fixtures/design/v1/basic.json";
import type { Design, Preset, ProjectMeta } from "../../domain";
import { fonts, log, presets, projects, templates, type Opened } from "../../ipc";
import { EditorScreen } from "./index";
import { templateNameError } from "./SaveTemplateDialog";

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  projects: { open: vi.fn(), list: vi.fn(), reapply: vi.fn() },
  presets: { list: vi.fn(), get: vi.fn() },
  templates: { save: vi.fn() },
  fonts: { list: vi.fn(), layout: vi.fn() },
  log: { error: vi.fn(), warn: vi.fn(), info: vi.fn() },
}));

const ID = "aaaaaaaaaaaaaaaa";
const DESIGN = basic as Design;
const PRESET = { id: "p1", name: "본관 1F 세로 DID", w: 1080, h: 1920 } as Preset;
const META = { v: 1, id: ID, name: "가을 정기세일", presetSourceId: "p1", preset: PRESET } as ProjectMeta;
const OPENED: Opened = { meta: META, design: DESIGN };
const SUMMARY: presets.PresetSummary[] = [{ id: "p1", name: "본관 1F 세로 DID", w: 1080, h: 1920, orientation: "portrait" }];
const appErr = (code: string, params: Record<string, string> = {}) => ({ code, message: `x ${code}`, params });
const user = userEvent.setup();

const openMock = vi.mocked(projects.open);
const reapplyMock = vi.mocked(projects.reapply);
const saveMock = vi.mocked(templates.save);

const renderEditor = () => render(<EditorScreen title="편집" projectId={ID} navigate={vi.fn()} />);
const loaded = () => screen.findByRole("heading", { name: "가을 정기세일" });

beforeEach(() => {
  vi.clearAllMocks();
  openMock.mockResolvedValue(OPENED);
  vi.mocked(projects.list).mockResolvedValue([{ id: ID, meta: META }]);
  vi.mocked(presets.list).mockResolvedValue(SUMMARY);
  vi.mocked(presets.get).mockResolvedValue({ ...PRESET, w: 1920, h: 1080 });
  vi.mocked(fonts.list).mockResolvedValue([]);
  vi.mocked(fonts.layout).mockImplementation(async (texts) => texts.map(() => ({ lines: [], contentHeight: 0, fallback: false })));
});

describe("열기·보기", () => {
  it("projects.open 으로 읽어 이름·프리셋·크기와 시안(읽기 전용)을 보인다", async () => {
    renderEditor();
    expect(await loaded()).toBeInTheDocument();
    expect(openMock).toHaveBeenCalledExactlyOnceWith(ID);
    expect(screen.getByText("본관 1F 세로 DID, 1080×1920")).toBeInTheDocument();
    const canvas = screen.getByTestId("canvas");
    expect(await within(canvas).findByRole("img", { name: "가을 정기세일" })).toHaveAttribute("viewBox", "0 0 1080 1920");
    expect(within(canvas).queryByRole("textbox")).not.toBeInTheDocument();
  });

  it("손상(E_FILE_BROKEN)이면 파일 자리에 프로젝트 이름, 내부 경로는 보이지 않는다", async () => {
    openMock.mockRejectedValue(appErr("E_FILE_BROKEN", { file: `projects/${ID}/design.json` }));
    renderEditor();
    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("E_FILE_BROKEN: 가을 정기세일: 파일을 읽을 수 없습니다");
    expect(alert).not.toHaveTextContent("design.json");
    expect(screen.queryByTestId("canvas")).not.toBeInTheDocument();
  });

  it("없는 id(null)도 E_FILE_BROKEN, 목록에 이름이 없으면 '이 프로젝트'", async () => {
    openMock.mockResolvedValue(null);
    vi.mocked(projects.list).mockResolvedValue([]);
    renderEditor();
    expect(await screen.findByRole("alert")).toHaveTextContent("E_FILE_BROKEN: 이 프로젝트: 파일을 읽을 수 없습니다");
    expect(log.warn).toHaveBeenCalledWith("editor projects_open E_FILE_BROKEN missing=true");
  });

  it("그 밖의 열기 실패는 받은 코드 그대로", async () => {
    openMock.mockRejectedValue(appErr("E_FILE_READ", { file: "x" }));
    renderEditor();
    expect(await screen.findByRole("alert")).toHaveTextContent("E_FILE_READ");
  });
});

describe("T10.6 최신 프리셋 다시 적용(화면)", () => {
  it("확인창 → presets.get 의 최신 값으로 projects.reapply, 새 시안과 알림을 보인다", async () => {
    const after: Opened = { meta: { ...META, preset: { ...PRESET, w: 1920, h: 1080 } }, design: { ...DESIGN, canvas: { ...DESIGN.canvas, w: 1920, h: 1080 } } };
    reapplyMock.mockResolvedValue(after);
    renderEditor();
    await loaded();
    const btn = screen.getByRole("button", { name: "최신 프리셋 다시 적용" });
    await waitFor(() => expect(btn).toBeEnabled());
    await user.click(btn);
    const dlg = screen.getByTestId("reapplyDlg");
    expect(dlg).toHaveTextContent("프리셋 '본관 1F 세로 DID'의 최신 값을 이 프로젝트에 적용합니다.");
    expect(reapplyMock).not.toHaveBeenCalled();
    await user.click(within(dlg).getByRole("button", { name: "적용" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("최신 프리셋 값을 적용했습니다."));
    expect(presets.get).toHaveBeenCalledWith("p1");
    expect(reapplyMock).toHaveBeenCalledExactlyOnceWith(ID, { ...PRESET, w: 1920, h: 1080 });
    expect(screen.getByText("본관 1F 세로 DID, 1920×1080")).toBeInTheDocument();
    expect(screen.queryByTestId("reapplyDlg")).not.toBeInTheDocument();
  });

  it("취소하면 적용하지 않는다", async () => {
    renderEditor();
    await loaded();
    await waitFor(() => expect(screen.getByTestId("reapplyPreset")).toBeEnabled());
    await user.click(screen.getByTestId("reapplyPreset"));
    await user.click(screen.getByRole("button", { name: "취소" }));
    expect(screen.queryByTestId("reapplyDlg")).not.toBeInTheDocument();
    expect(reapplyMock).not.toHaveBeenCalled();
  });

  it("원래 프리셋이 지워졌으면 버튼 비활성과 이유", async () => {
    vi.mocked(presets.list).mockResolvedValue([]);
    renderEditor();
    await loaded();
    const hint = await screen.findByText("원래 프리셋이 삭제되어 다시 적용할 수 없습니다.");
    const btn = screen.getByTestId("reapplyPreset");
    expect(btn).toBeDisabled();
    expect(btn).toHaveAttribute("aria-describedby", hint.id);
  });

  it("확인 사이 프리셋이 지워졌으면(get null) 적용하지 않고 비활성", async () => {
    vi.mocked(presets.get).mockResolvedValue(null);
    renderEditor();
    await loaded();
    await waitFor(() => expect(screen.getByTestId("reapplyPreset")).toBeEnabled());
    await user.click(screen.getByTestId("reapplyPreset"));
    await user.click(screen.getByRole("button", { name: "적용" }));
    await waitFor(() => expect(screen.getByTestId("reapplyPreset")).toBeDisabled());
    expect(reapplyMock).not.toHaveBeenCalled();
  });

  it("적용 실패는 확인창 안 적용 버튼 근처에, 창은 그대로", async () => {
    reapplyMock.mockRejectedValue(appErr("E_SAVE", { path: "design.json" }));
    renderEditor();
    await loaded();
    await waitFor(() => expect(screen.getByTestId("reapplyPreset")).toBeEnabled());
    await user.click(screen.getByTestId("reapplyPreset"));
    await user.click(screen.getByRole("button", { name: "적용" }));
    expect(await within(screen.getByTestId("reapplyDlg")).findByRole("alert")).toHaveTextContent("E_SAVE");
    expect(screen.getByRole("button", { name: "적용" })).toBeEnabled();
  });
});

describe("T4.2 내 템플릿 저장(화면)", () => {
  const openDialog = async () => {
    renderEditor();
    await loaded();
    await user.click(screen.getByRole("button", { name: "내 템플릿으로 저장" }));
    return screen.getByTestId("saveTplDlg");
  };

  it("이름(앞뒤 공백 제거)과 지금 시안으로 templates.save, 저장 알림", async () => {
    saveMock.mockResolvedValue({ id: "t1", name: "봄세일 세로 v2", orientation: "portrait", builtin: false, design: DESIGN });
    const dlg = await openDialog();
    await user.type(within(dlg).getByLabelText("템플릿 이름"), "  봄세일 세로 v2 ");
    await user.click(within(dlg).getByRole("button", { name: "저장" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("'봄세일 세로 v2' 템플릿을 저장했습니다."));
    expect(saveMock).toHaveBeenCalledExactlyOnceWith("봄세일 세로 v2", DESIGN);
    expect(screen.queryByTestId("saveTplDlg")).not.toBeInTheDocument();
  });

  it("빈 이름은 E_REQUIRED, 41자는 E_RANGE — 저장하지 않고 칸 옆에, 값은 그대로", async () => {
    const dlg = await openDialog();
    const input = within(dlg).getByLabelText("템플릿 이름");
    await user.type(input, "   ");
    await user.click(within(dlg).getByRole("button", { name: "저장" }));
    expect(within(dlg).getByRole("alert")).toHaveTextContent("E_REQUIRED: 템플릿 이름을(를) 입력하세요");
    await user.clear(input);
    await user.type(input, "가".repeat(41));
    await user.click(within(dlg).getByRole("button", { name: "저장" }));
    expect(within(dlg).getByRole("alert")).toHaveTextContent("E_RANGE: 템플릿 이름은(는) 1~40 사이여야 합니다");
    expect(input).toHaveValue("가".repeat(41));
    expect(input).toHaveAttribute("aria-invalid", "true");
    expect(saveMock).not.toHaveBeenCalled();
  });

  it("백엔드 E_DUP_NAME 은 칸 옆, E_SAVE 는 저장 버튼 근처 — 넣은 값 유지", async () => {
    saveMock.mockRejectedValueOnce(appErr("E_DUP_NAME", { field: "name" })).mockRejectedValueOnce(appErr("E_SAVE", { path: "t.json" }));
    const dlg = await openDialog();
    const input = within(dlg).getByLabelText("템플릿 이름");
    await user.type(input, "세일 세로");
    await user.click(within(dlg).getByRole("button", { name: "저장" }));
    const dup = await within(dlg).findByRole("alert");
    expect(dup).toHaveTextContent("E_DUP_NAME: 같은 이름이 이미 있습니다");
    expect(input.getAttribute("aria-describedby")).toContain(dup.id);
    await user.click(within(dlg).getByRole("button", { name: "저장" }));
    await waitFor(() => expect(within(dlg).getByRole("alert")).toHaveTextContent("E_SAVE"));
    expect(input).toHaveValue("세일 세로");
    expect(input).not.toHaveAttribute("aria-invalid");
  });

  it("templateNameError: 40자까지 통과", () => {
    expect(templateNameError(" " + "가".repeat(40) + " ")).toBeNull();
    expect(templateNameError("가".repeat(41))?.code).toBe("E_RANGE");
  });
});
