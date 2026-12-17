import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { AppError, presets } from "../../ipc";
import { formatTime } from "../../ui/format";
import { format, setLanguage } from "../../ui/messages";
import { StatusSlots, useStatusTarget } from "../../ui/statusSlot";
import { PresetsScreen } from "./index";
import { newPreset } from "./presetDraft";

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  presets: { list: vi.fn(), get: vi.fn(), validate: vi.fn(), save: vi.fn(), duplicate: vi.fn(), remove: vi.fn() },
  fonts: { list: vi.fn(async () => [{ family: "Pretendard", weights: [400, 700], source: "builtin", files: [] }]) },
}));

const listMock = vi.mocked(presets.list);
const saveMock = vi.mocked(presets.save);

const P1: presets.PresetSummary = { id: "p1", name: "본관 1F 세로", w: 1080, h: 1920, orientation: "portrait" };
const P2: presets.PresetSummary = { id: "p2", name: "에스컬레이터 가로", w: 1920, h: 1080, orientation: "landscape" };
const SAVED_AT = new Date(2026, 11, 17, 8, 22);

/** 상태줄 왼쪽 자리(shell StatusBar 대신). */
function Bar() {
  return <footer data-testid="status" ref={useStatusTarget("left")} />;
}

const renderScreen = () =>
  render(
    <StatusSlots>
      <PresetsScreen title="프리셋" />
      <Bar />
    </StatusSlots>,
  );
const status = () => screen.getByTestId("status");
const clickSave = async () => {
  await waitFor(() => expect(screen.getByTestId("pname")).toHaveValue(P1.name));
  await waitFor(() => expect(screen.getByTestId("save")).toBeEnabled());
  await userEvent.click(screen.getByTestId("save"));
};

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["Date"] });
  vi.setSystemTime(SAVED_AT);
  listMock.mockReset();
  saveMock.mockReset();
  listMock.mockResolvedValue([P1, P2]);
  vi.mocked(presets.get).mockImplementation(async (id) => ({ ...newPreset(), id, name: P1.name }));
  vi.mocked(presets.validate).mockResolvedValue({ errors: [], warnings: [], fileNameExample: null });
});

afterEach(() => {
  vi.useRealTimers();
});

describe("프리셋 상태줄 (F28)", () => {
  it("T28.1 개수는 늘 보이고 저장에 성공하면 저장 글과 시각이 붙는다", async () => {
    saveMock.mockResolvedValue({ preset: { ...newPreset(), id: "p1", name: P1.name }, warnings: [] });
    renderScreen();
    await waitFor(() => expect(status()).toHaveTextContent(/^프리셋 2개$/));
    await clickSave();
    await waitFor(() => expect(status()).toHaveTextContent(`프리셋 2개, 프리셋을 저장했습니다 ${formatTime(SAVED_AT)}`));
    act(() => setLanguage("en"));
    // en 시각에는 좁은 공백(U+202F)이 들어 있어 공백을 접는 toHaveTextContent 대신 그대로 비교한다.
    expect(status().textContent).toBe(`Presets: 2, saved ${formatTime(SAVED_AT)}`);
  });

  it("T28.2 저장에 실패하면 상태줄은 그대로이고 오류는 지금 자리에 보인다", async () => {
    saveMock.mockRejectedValue(new AppError("E_SAVE", "presets_save E_SAVE", {}));
    renderScreen();
    await clickSave();
    expect(await screen.findByRole("alert")).toHaveTextContent("E_SAVE");
    expect(status()).toHaveTextContent(/^프리셋 2개$/);
  });

  it("T28.2 칸 오류로 저장이 거부돼도 상태줄은 그대로다", async () => {
    saveMock.mockRejectedValue(new AppError("E_DUP_NAME", "presets_save E_DUP_NAME", { field: "name" }));
    renderScreen();
    await clickSave();
    expect(await screen.findByTestId("err-name")).toHaveTextContent("E_DUP_NAME");
    expect(status()).toHaveTextContent(/^프리셋 2개$/);
  });

  describe("새 프리셋 저장 뒤 목록 다시 읽기", () => {
    const P3: presets.PresetSummary = { id: "p3", name: "새 프리셋", w: 1080, h: 1920, orientation: "portrait" };
    let reloadDone: (list: presets.PresetSummary[]) => void = () => {};
    let reloadFail: (e: unknown) => void = () => {};
    const saveNew = async () => {
      listMock.mockResolvedValueOnce([P1, P2]).mockImplementationOnce(
        () =>
          new Promise((resolve, reject) => {
            reloadDone = resolve;
            reloadFail = reject;
          }),
      );
      saveMock.mockResolvedValue({ preset: { ...newPreset(), id: P3.id, name: P3.name }, warnings: [] });
      renderScreen();
      await waitFor(() => expect(screen.getByTestId("add")).toBeEnabled());
      await userEvent.click(screen.getByTestId("add"));
      await userEvent.type(screen.getByTestId("pname"), P3.name);
      await waitFor(() => expect(screen.getByTestId("save")).toBeEnabled());
      await userEvent.click(screen.getByTestId("save"));
      await waitFor(() => expect(listMock).toHaveBeenCalledTimes(2));
      expect(status()).toHaveTextContent(/^프리셋 2개$/);
    };

    it("T28.1 저장 알림은 다시 읽은 새 개수와 함께 뜬다", async () => {
      await saveNew();
      await act(async () => reloadDone([P1, P2, P3]));
      await waitFor(() => expect(status()).toHaveTextContent(`프리셋 3개, 프리셋을 저장했습니다 ${formatTime(SAVED_AT)}`));
    });

    it("T28.2 다시 읽기가 실패하면 저장 알림 없이 오류만 보인다", async () => {
      await saveNew();
      await act(async () => reloadFail(new AppError("E_IPC", "presets_list E_IPC", { cmd: "presets_list" })));
      expect(await screen.findByRole("alert")).toHaveTextContent("E_IPC");
      expect(status()).toHaveTextContent(/^프리셋 2개$/);
    });
  });

  it.each(["ko", "en"] as const)("T28.3 화면을 떠나면 저장 알림이 비워진다 (%s)", async (lang) => {
    act(() => setLanguage(lang));
    saveMock.mockResolvedValue({ preset: { ...newPreset(), id: "p1", name: P1.name }, warnings: [] });
    const view = (shown: boolean) => (
      <StatusSlots>
        {shown && <PresetsScreen title="프리셋" />}
        <Bar />
      </StatusSlots>
    );
    const { rerender } = render(view(true));
    await clickSave();
    const savedText = format("I_PRESETS_SAVED_AT", { n: 2, time: formatTime(SAVED_AT) });
    await waitFor(() => expect(status().textContent).toBe(savedText));
    rerender(view(false));
    expect(status()).toBeEmptyDOMElement();
    rerender(view(true));
    await waitFor(() => expect(status().textContent).toBe(format("L_PRESETS_COUNT", { n: 2 })));
    expect(status().textContent).not.toContain(savedText);
  });
});
