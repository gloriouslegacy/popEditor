import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { AppError, log, presets } from "../../ipc";
import { setLanguage } from "../../ui/messages";
import { PresetsScreen } from "./index";
import { newPreset } from "./presetDraft";

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  presets: { list: vi.fn(), duplicate: vi.fn(), remove: vi.fn(), get: vi.fn(), validate: vi.fn(), save: vi.fn() },
  fonts: { list: vi.fn(async () => [{ family: "Pretendard", weights: [400, 700], source: "builtin", files: [] }]) },
}));

const listMock = vi.mocked(presets.list);
const duplicateMock = vi.mocked(presets.duplicate);
const removeMock = vi.mocked(presets.remove);
const getMock = vi.mocked(presets.get);
const validateMock = vi.mocked(presets.validate);
const saveMock = vi.mocked(presets.save);

type Summary = presets.PresetSummary;
const PORTRAIT: Summary = { id: "p1", name: "본관 1F 세로", w: 1080, h: 1920, orientation: "portrait" };
const LANDSCAPE: Summary = { id: "p2", name: "에스컬레이터 가로", w: 1920, h: 1080, orientation: "landscape" };
const SQUARE: Summary = { id: "p3", name: "기둥 정사각", w: 1080, h: 1080, orientation: "square" };
const PORTRAIT_ROW = "본관 1F 세로 · 1080×1920 · 세로";

const renderScreen = () => render(<PresetsScreen title="프리셋" />);
/** 테스트가 직접 풀 때까지 대기하는 Promise(요청 중 상태 확인용). */
const deferred = <T,>() => {
  let resolve!: (v: T) => void;
  const promise = new Promise<T>((r) => (resolve = r));
  return { promise, resolve };
};
const items = () => screen.getByTestId("items");

beforeEach(() => {
  listMock.mockReset();
  duplicateMock.mockReset();
  removeMock.mockReset();
  // 폼(E9b)이 선택한 프리셋을 읽고 검사한다: 목록 요약의 이름으로 채운 기본값.
  getMock.mockImplementation(async (id) => ({ ...newPreset(), id, name: [PORTRAIT, LANDSCAPE].find((p) => p.id === id)?.name ?? id }));
  validateMock.mockResolvedValue({ errors: [], warnings: [], fileNameExample: null });
});

describe("PresetsScreen 목록", () => {
  it("이름 · 너비×높이 · 방향을 명세 예시 그대로 보인다", async () => {
    listMock.mockResolvedValue([PORTRAIT]);
    renderScreen();
    expect(await within(items()).findByRole("button", { name: PORTRAIT_ROW })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "프리셋" })).toBeInTheDocument();
  });

  it("방향 3종을 가로·세로·정사각으로 보인다", async () => {
    listMock.mockResolvedValue([LANDSCAPE, PORTRAIT, SQUARE]);
    renderScreen();
    await within(items()).findByRole("button", { name: PORTRAIT_ROW });
    expect(within(items()).getAllByRole("button").map((b) => b.textContent)).toEqual([
      "에스컬레이터 가로 · 1920×1080 · 가로",
      PORTRAIT_ROW,
      "기둥 정사각 · 1080×1080 · 정사각",
    ]);
  });

  it("목록 실패는 formatError 문구로 보이고 빈 목록 안내는 띄우지 않는다", async () => {
    listMock.mockRejectedValue(new AppError("E_IPC", "presets_list E_IPC", { cmd: "presets_list" }));
    renderScreen();
    expect(await screen.findByRole("alert")).toHaveTextContent("E_IPC: 내부 오류가 발생했습니다 (presets_list)");
    expect(screen.queryByText("아직 프리셋이 없습니다.")).not.toBeInTheDocument();
  });

  it("AppError 가 아닌 예외도 E_IPC 문구로 보이고 앱 로그에 ERROR 한 줄 남긴다", async () => {
    const errSpy = vi.spyOn(log, "error").mockImplementation(() => {});
    listMock.mockRejectedValue(new TypeError("boom"));
    renderScreen();
    expect(await screen.findByRole("alert")).toHaveTextContent("E_IPC: 내부 오류가 발생했습니다 (presets)");
    expect(errSpy).toHaveBeenCalledExactlyOnceWith("presets E_IPC");
    errSpy.mockRestore();
  });

  it("백엔드 AppError 는 화면에서 다시 로그하지 않는다", async () => {
    const errSpy = vi.spyOn(log, "error").mockImplementation(() => {});
    listMock.mockRejectedValue(new AppError("E_SAVE", "presets_list E_SAVE", {}));
    renderScreen();
    await screen.findByRole("alert");
    expect(errSpy).not.toHaveBeenCalled();
    errSpy.mockRestore();
  });

  it("presets_get 이 null 이면 E_IPC 문구로 보이고 앱 로그에 ERROR 한 줄만 남긴다", async () => {
    const errSpy = vi.spyOn(log, "error").mockImplementation(() => {});
    listMock.mockResolvedValue([PORTRAIT]);
    getMock.mockResolvedValue(null);
    renderScreen();
    expect(await screen.findByRole("alert")).toHaveTextContent("E_IPC: 내부 오류가 발생했습니다 (presets_get)");
    expect(errSpy).toHaveBeenCalledExactlyOnceWith("presets_get null");
    errSpy.mockRestore();
  });
});

describe("PresetsScreen 선택·추가", () => {
  it("선택하면 그 프리셋을 폼에, 추가하면 새 프리셋 기본값", async () => {
    listMock.mockResolvedValue([PORTRAIT, LANDSCAPE]);
    renderScreen();
    expect(screen.getByTestId("dup")).toBeDisabled();
    expect(screen.getByTestId("del")).toBeDisabled();
    await userEvent.click(await within(items()).findByRole("button", { name: "에스컬레이터 가로 · 1920×1080 · 가로" }));
    await waitFor(() => expect(screen.getByTestId("pname")).toHaveValue("에스컬레이터 가로"));
    expect(within(items()).getByRole("button", { name: "에스컬레이터 가로 · 1920×1080 · 가로" })).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByTestId("dup")).toBeEnabled();
    await userEvent.click(screen.getByTestId("add"));
    await waitFor(() => expect(screen.getByTestId("pname")).toHaveValue(""));
    expect(screen.getByTestId("dup")).toBeDisabled();
    expect(screen.getByTestId("del")).toBeDisabled();
  });
});

describe("PresetsScreen 저장 중", () => {
  it("저장이 끝날 때까지 목록 항목·추가·복제·삭제를 막고 끝나면 푼다", async () => {
    const pending = deferred<presets.SaveResult>();
    listMock.mockResolvedValue([PORTRAIT, LANDSCAPE]);
    saveMock.mockReturnValue(pending.promise);
    renderScreen();
    await waitFor(() => expect(screen.getByTestId("pname")).toHaveValue(PORTRAIT.name));
    await waitFor(() => expect(screen.getByTestId("save")).toBeEnabled());
    await userEvent.click(screen.getByTestId("save"));
    const locked = () => [...within(items()).getAllByRole("button"), ...["add", "dup", "del"].map((t) => screen.getByTestId(t))];
    locked().forEach((b) => expect(b).toBeDisabled());
    pending.resolve({ preset: { ...newPreset(), id: "p1", name: PORTRAIT.name }, warnings: [] });
    await waitFor(() => expect(screen.getByTestId("dup")).toBeEnabled());
    locked().forEach((b) => expect(b).toBeEnabled());
    expect(saveMock).toHaveBeenCalledTimes(1);
  });
});

describe("PresetsScreen 복제", () => {
  it("복제하면 목록을 다시 읽고 복사본을 선택한다", async () => {
    const copy: Summary = { ...PORTRAIT, id: "p9", name: "본관 1F 세로 복사본" };
    listMock.mockResolvedValueOnce([PORTRAIT]).mockResolvedValueOnce([PORTRAIT, copy]);
    duplicateMock.mockResolvedValue({ preset: { id: "p9" } as presets.SaveResult["preset"], warnings: [] });
    getMock.mockImplementation(async (id) => ({ ...newPreset(), id, name: id === "p9" ? copy.name : PORTRAIT.name }));
    renderScreen();
    await userEvent.click(await within(items()).findByRole("button", { name: PORTRAIT_ROW }));
    await userEvent.click(screen.getByTestId("dup"));
    expect(duplicateMock).toHaveBeenCalledWith("p1", "ko");
    expect(await within(items()).findByRole("button", { name: "본관 1F 세로 복사본 · 1080×1920 · 세로" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    expect(listMock).toHaveBeenCalledTimes(2);
    await waitFor(() => expect(getMock).toHaveBeenLastCalledWith("p9"));
    await waitFor(() => expect(screen.getByTestId("pname")).toHaveValue("본관 1F 세로 복사본"));
  });

  it("복제 실패는 formatError 문구로 보인다", async () => {
    listMock.mockResolvedValue([PORTRAIT]);
    duplicateMock.mockRejectedValue(new AppError("E_SAVE", "presets_duplicate E_SAVE", { path: "presets" }));
    renderScreen();
    await userEvent.click(await within(items()).findByRole("button", { name: PORTRAIT_ROW }));
    await userEvent.click(screen.getByTestId("dup"));
    expect(await screen.findByRole("alert")).toHaveTextContent("E_SAVE: 저장하지 못했습니다: presets — 디스크 공간·권한을 확인하세요");
    expect(listMock).toHaveBeenCalledTimes(1);
  });

  it("요청 중에는 버튼을 막아 더블클릭해도 duplicate 를 한 번만 부른다", async () => {
    const pending = deferred<presets.SaveResult | null>();
    listMock.mockResolvedValue([PORTRAIT]);
    duplicateMock.mockReturnValue(pending.promise);
    renderScreen();
    await userEvent.click(await within(items()).findByRole("button", { name: PORTRAIT_ROW }));
    act(() => setLanguage("en"));
    await userEvent.dblClick(screen.getByTestId("dup"));
    expect(await screen.findByTestId("save")).toBeDisabled();
    expect(screen.getByTestId("add")).toBeDisabled();
    expect(screen.getByTestId("dup")).toBeDisabled();
    expect(screen.getByTestId("del")).toBeDisabled();
    pending.resolve(null);
    await waitFor(() => expect(screen.getByTestId("dup")).toBeEnabled());
    expect(duplicateMock).toHaveBeenCalledExactlyOnceWith("p1", "en");
  });
});

describe("PresetsScreen 삭제", () => {
  const openConfirm = async () => {
    await userEvent.click(await within(items()).findByRole("button", { name: PORTRAIT_ROW }));
    await userEvent.click(screen.getByTestId("del"));
    expect(screen.getByText("본관 1F 세로을(를) 삭제할까요?")).toBeInTheDocument();
  };

  it("확인하면 remove(id) 후 목록을 다시 읽고 선택을 푼다", async () => {
    listMock.mockResolvedValueOnce([PORTRAIT, LANDSCAPE]).mockResolvedValueOnce([LANDSCAPE]);
    removeMock.mockResolvedValue(null);
    renderScreen();
    await openConfirm();
    expect(removeMock).not.toHaveBeenCalled();
    await userEvent.click(screen.getByTestId("delYes"));
    expect(removeMock).toHaveBeenCalledWith("p1");
    await waitFor(() => expect(within(items()).queryByRole("button", { name: PORTRAIT_ROW })).not.toBeInTheDocument());
    expect(listMock).toHaveBeenCalledTimes(2);
    expect(screen.queryByTestId("pname")).not.toBeInTheDocument();
    expect(screen.getByTestId("del")).toBeDisabled();
  });

  it("취소하면 remove 를 부르지 않고 삭제 버튼으로 돌아간다", async () => {
    listMock.mockResolvedValue([PORTRAIT]);
    renderScreen();
    await openConfirm();
    await userEvent.click(screen.getByTestId("delNo"));
    expect(removeMock).not.toHaveBeenCalled();
    expect(screen.queryByText("본관 1F 세로을(를) 삭제할까요?")).not.toBeInTheDocument();
    expect(screen.getByTestId("del")).toBeEnabled();
  });

  it("요청 중에는 확인 버튼을 막아 더블클릭해도 remove 를 한 번만 부른다", async () => {
    const pending = deferred<null>();
    listMock.mockResolvedValue([PORTRAIT]);
    removeMock.mockReturnValue(pending.promise);
    renderScreen();
    await openConfirm();
    await userEvent.dblClick(screen.getByTestId("delYes"));
    expect(screen.getByTestId("delYes")).toBeDisabled();
    pending.resolve(null);
    await waitFor(() => expect(listMock).toHaveBeenCalledTimes(2));
    expect(removeMock).toHaveBeenCalledTimes(1);
  });

  it("삭제 실패는 formatError 문구로 보이고 목록은 그대로다", async () => {
    listMock.mockResolvedValue([PORTRAIT]);
    removeMock.mockRejectedValue(new AppError("E_SAVE", "presets_remove E_SAVE", { path: "presets" }));
    renderScreen();
    await openConfirm();
    await userEvent.click(screen.getByTestId("delYes"));
    expect(await screen.findByRole("alert")).toHaveTextContent("E_SAVE: 저장하지 못했습니다: presets");
    expect(within(items()).getByRole("button", { name: PORTRAIT_ROW })).toBeInTheDocument();
    expect(listMock).toHaveBeenCalledTimes(1);
  });
});

describe("PresetsScreen 편집 묶음 (T21.2)", () => {
  const titles = (pane: string) =>
    within(screen.getByTestId(pane))
      .getAllByRole("heading", { level: 3, hidden: true })
      .map((h) => h.textContent);

  it("탭마다 묶음 제목을 목업 순서로 보이고 로고 추가·문구 추가 단추가 있다", async () => {
    listMock.mockResolvedValue([PORTRAIT]);
    renderScreen();
    await waitFor(() => expect(screen.getByTestId("pname")).toHaveValue(PORTRAIT.name));
    expect(titles("res")).toEqual(["크기", "비디오월 분할"]);
    expect(titles("out")).toEqual(["형식", "파일 이름"]);
    expect(titles("brand")).toEqual(["로고", "색 팔레트", "폰트", "필수 문구"]);
    expect(titles("safe")).toEqual(["안전 여백 (px)", "배치 규칙"]);
    expect(screen.getByLabelText("로고 추가")).toBe(screen.getByTestId("logoFile"));
    expect(screen.getByTestId("textAdd")).toHaveTextContent(/^문구 추가$/);
  });

  it("저장 중에는 저장 단추가 저장하는 중… 으로 바뀌어 막히고 끝나면 저장으로 돌아온다", async () => {
    const pending = deferred<presets.SaveResult>();
    listMock.mockResolvedValue([PORTRAIT]);
    saveMock.mockReturnValue(pending.promise);
    renderScreen();
    await waitFor(() => expect(screen.getByTestId("save")).toBeEnabled());
    expect(screen.getByTestId("save")).toHaveTextContent(/^저장$/);
    await userEvent.click(screen.getByTestId("save"));
    expect(screen.getByTestId("save")).toHaveTextContent(/^저장하는 중…$/);
    expect(screen.getByTestId("save")).toBeDisabled();
    pending.resolve({ preset: { ...newPreset(), id: "p1", name: PORTRAIT.name }, warnings: [] });
    await waitFor(() => expect(screen.getByTestId("save")).toHaveTextContent(/^저장$/));
  });
});
