import { StrictMode, createElement, useState } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, renderHook, screen } from "@testing-library/react";
import basic from "../../../shared/fixtures/design/v1/basic.json";
import type { Design, ProjectMeta } from "../../domain";
import { AppError, log, projects } from "../../ipc";
import { setLanguage } from "../../ui/messages";
import { SaveStatus } from "./index";
import { useAutosave } from "./useAutosave";

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  projects: { saveDesign: vi.fn() },
  log: { error: vi.fn(), warn: vi.fn(), info: vi.fn() },
}));

const ID = "aaaaaaaaaaaaaaaa";
const BASE = basic as Design;
/** 구분되는 시안 값 n. */
const v = (n: number): Design => ({ ...BASE, canvas: { ...BASE.canvas, background: `#00000${n}` } });
const META = { id: ID } as ProjectMeta;
const E_SAVE = new AppError("E_SAVE", "projects_save_design E_SAVE", { path: "design.json" });
const saveMock = vi.mocked(projects.saveDesign);
const tick = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));

/** 화면처럼 시안을 state 에 들고 바꿀 때마다 자동 저장에 넘기는 부품. */
function useEditor(id: string) {
  const [design, setDesign] = useState(BASE);
  const change = useAutosave(id);
  return {
    design,
    edit: (d: Design) => {
      setDesign(d);
      change(d);
    },
    run: change.run,
  };
}

const mount = (id = ID) => renderHook(({ pid }) => useEditor(pid), { initialProps: { pid: id } });
const showStatus = () => render(createElement(SaveStatus));

beforeEach(() => {
  vi.useFakeTimers();
  vi.clearAllMocks();
  saveMock.mockResolvedValue(META);
});

afterEach(() => {
  vi.useRealTimers();
});

describe("T10.2 자동 저장", () => {
  it("마지막 변경 300ms 뒤 최신 값으로 한 번 저장한다", async () => {
    const { result } = mount();
    act(() => result.current.edit(v(1)));
    await tick(100);
    act(() => result.current.edit(v(2)));
    await tick(100);
    act(() => result.current.edit(v(3)));
    await tick(299);
    expect(saveMock).not.toHaveBeenCalled();
    await tick(1);
    expect(saveMock).toHaveBeenCalledExactlyOnceWith(ID, v(3));
    await tick(2000);
    expect(saveMock).toHaveBeenCalledOnce();
  });

  it("계속 바뀌어도 첫 변경 뒤 1초 안에 저장을 시작한다(maxWait)", async () => {
    const { result } = mount();
    for (let n = 1; n <= 5; n++) {
      act(() => result.current.edit(v(n)));
      if (n < 5) await tick(200);
    }
    await tick(199);
    expect(saveMock).not.toHaveBeenCalled();
    await tick(1);
    expect(saveMock).toHaveBeenCalledExactlyOnceWith(ID, v(5));
  });

  it("저장 중 새 변경은 끝난 뒤 최신 값으로 한 번 더 저장한다", async () => {
    let finish!: (m: ProjectMeta) => void;
    saveMock.mockReturnValueOnce(new Promise((r) => (finish = r)));
    const { result } = mount();
    showStatus();
    act(() => result.current.edit(v(1)));
    await tick(300);
    expect(screen.getByText("저장 중")).toBeInTheDocument();
    act(() => result.current.edit(v(2)));
    act(() => result.current.edit(v(3)));
    await tick(2000);
    expect(saveMock).toHaveBeenCalledOnce();
    await act(async () => finish(META));
    expect(saveMock).toHaveBeenCalledTimes(2);
    expect(saveMock).toHaveBeenLastCalledWith(ID, v(3));
    await tick(0);
    expect(screen.getByText(/^자동 저장됨 오[전후]\s\d{1,2}:\d\d$/)).toBeInTheDocument();
  });

  it("저장 시각은 그릴 때 화면 언어로 표기한다(T14.4 ko 오후 3:04 · en 3:04 PM)", async () => {
    vi.setSystemTime(new Date(2026, 11, 15, 15, 4));
    const { result } = mount();
    const { rerender } = showStatus();
    act(() => result.current.edit(v(1)));
    await tick(300);
    expect(screen.getByText(/^자동 저장됨 오후\s3:04$/)).toBeInTheDocument();
    act(() => setLanguage("en"));
    rerender(createElement(SaveStatus));
    expect(screen.getByText(/^Autosaved 3:04\sPM$/)).toBeInTheDocument();
  });

  it("실패하면 E_SAVE 표시·화면 값 유지, 30초마다 최신 값으로 재시도하고 성공하면 멈춘다", async () => {
    saveMock.mockRejectedValueOnce(E_SAVE).mockRejectedValueOnce(E_SAVE).mockRejectedValueOnce(E_SAVE);
    const { result } = mount();
    showStatus();
    act(() => result.current.edit(v(1)));
    await tick(300);
    expect(screen.getByText(/^E_SAVE: 저장하지 못했습니다/)).toBeInTheDocument();
    expect(result.current.design).toEqual(v(1));
    // 실패 중 새 변경: 화면 값은 새 값, 저장은 최신 값으로.
    act(() => result.current.edit(v(2)));
    await tick(300);
    expect(saveMock).toHaveBeenNthCalledWith(2, ID, v(2));
    expect(result.current.design).toEqual(v(2));
    await tick(29_999);
    expect(saveMock).toHaveBeenCalledTimes(2);
    await tick(1);
    expect(saveMock).toHaveBeenNthCalledWith(3, ID, v(2));
    await tick(30_000);
    expect(saveMock).toHaveBeenNthCalledWith(4, ID, v(2));
    expect(screen.getByText(/^자동 저장됨/)).toBeInTheDocument();
    await tick(120_000);
    expect(saveMock).toHaveBeenCalledTimes(4);
    expect(result.current.design).toEqual(v(2));
  });

  it("없는 프로젝트(null)는 E_FILE_BROKEN 실패로 보이고 WARN 한 줄", async () => {
    saveMock.mockResolvedValueOnce(null);
    const { result } = mount();
    showStatus();
    act(() => result.current.edit(v(1)));
    await tick(300);
    expect(screen.getByText("E_FILE_BROKEN: 이 프로젝트: 파일을 읽을 수 없습니다")).toBeInTheDocument();
    expect(log.warn).toHaveBeenCalledOnce();
  });

  it("언마운트하면 타이머를 지우고 남은 변경을 한 번만 보낸다(재시도 없음)", async () => {
    saveMock.mockRejectedValue(E_SAVE);
    const { result, unmount } = mount();
    act(() => result.current.edit(v(1)));
    await tick(300);
    expect(saveMock).toHaveBeenCalledOnce();
    unmount();
    await tick(0);
    expect(saveMock).toHaveBeenCalledTimes(2);
    expect(log.error).toHaveBeenCalledOnce();
    await tick(120_000);
    expect(saveMock).toHaveBeenCalledTimes(2);
  });

  it("변경이 없으면 언마운트 뒤 저장하지 않는다", async () => {
    const { unmount } = mount();
    unmount();
    await tick(120_000);
    expect(saveMock).not.toHaveBeenCalled();
  });

  it("프로젝트가 바뀌면 이전 프로젝트의 남은 변경은 이전 id 로, 새 변경은 새 id 로", async () => {
    const OTHER = "bbbbbbbbbbbbbbbb";
    const { result, rerender } = mount();
    act(() => result.current.edit(v(1)));
    rerender({ pid: OTHER });
    await tick(0);
    expect(saveMock).toHaveBeenCalledExactlyOnceWith(ID, v(1));
    act(() => result.current.edit(v(2)));
    await tick(300);
    expect(saveMock).toHaveBeenLastCalledWith(OTHER, v(2));
    await tick(120_000);
    expect(saveMock).toHaveBeenCalledTimes(2);
  });

  it("StrictMode 이중 effect 뒤에도 저장한다", async () => {
    const { result } = renderHook(() => useAutosave(ID), { wrapper: StrictMode });
    act(() => result.current(v(1)));
    await tick(300);
    expect(saveMock).toHaveBeenCalledExactlyOnceWith(ID, v(1));
  });
});

const OTHER = "bbbbbbbbbbbbbbbb";
/** 직접 끝내는 저장 응답 하나를 다음 호출에 건다. */
function holdSave() {
  const h = {} as { ok: (m: ProjectMeta) => void; fail: (e: unknown) => void };
  saveMock.mockReturnValueOnce(new Promise((ok, fail) => Object.assign(h, { ok, fail })));
  return h;
}

describe("늦은 응답 · run", () => {
  it("이전 프로젝트의 늦은 성공은 새 프로젝트 상태를 덮지 않는다", async () => {
    const old = holdSave();
    saveMock.mockRejectedValueOnce(E_SAVE);
    const { result, rerender } = mount();
    showStatus();
    act(() => result.current.edit(v(1)));
    await tick(300);
    rerender({ pid: OTHER });
    act(() => result.current.edit(v(2)));
    await tick(300);
    expect(saveMock).toHaveBeenLastCalledWith(OTHER, v(2));
    expect(screen.getByText(/^E_SAVE: 저장하지 못했습니다/)).toBeInTheDocument();
    await act(async () => old.ok(META));
    expect(screen.getByText(/^E_SAVE: 저장하지 못했습니다/)).toBeInTheDocument();
    expect(screen.queryByText(/^자동 저장됨/)).toBeNull();
  });

  it("이전 프로젝트의 늦은 실패는 새 프로젝트 오류로 보이지 않고 ERROR 한 줄, 재시도 없음", async () => {
    const old = holdSave();
    const { result, rerender } = mount();
    showStatus();
    act(() => result.current.edit(v(1)));
    await tick(300);
    rerender({ pid: OTHER });
    act(() => result.current.edit(v(2)));
    await tick(300);
    expect(screen.getByText(/^자동 저장됨/)).toBeInTheDocument();
    await act(async () => old.fail(E_SAVE));
    expect(screen.queryByText(/E_SAVE/)).toBeNull();
    expect(screen.getByText(/^자동 저장됨/)).toBeInTheDocument();
    expect(log.error).toHaveBeenCalledOnce();
    await tick(120_000);
    expect(saveMock).toHaveBeenCalledTimes(2);
  });

  it("run 은 진행 중 저장이 끝난 뒤 action 을 실행하고 그 결과를 돌려준다", async () => {
    const save = holdSave();
    const { result } = mount();
    const action = vi.fn(() => "applied");
    act(() => result.current.edit(v(1)));
    await tick(300);
    let done!: Promise<string>;
    act(() => void (done = result.current.run(action)));
    await tick(2000);
    expect(action).not.toHaveBeenCalled();
    await act(async () => save.ok(META));
    expect(action).toHaveBeenCalledOnce();
    await expect(done).resolves.toBe("applied");
    expect(saveMock).toHaveBeenCalledOnce();
  });

  it("run 은 대기 중이던 변경을 버리고, 성공하면 action 안의 변경도 버린다(부르는 쪽이 결과로 화면을 바꿈)", async () => {
    const save = holdSave();
    const { result } = mount();
    act(() => result.current.edit(v(1)));
    await tick(300);
    act(() => result.current.edit(v(2)));
    act(() => void result.current.run(() => result.current.edit(v(3))));
    await act(async () => save.ok(META));
    await tick(120_000);
    expect(saveMock).toHaveBeenCalledOnce();
    expect(saveMock).toHaveBeenCalledWith(ID, v(1));
  });

  it("run 의 action 이 실패하면 action 안의 변경은 끝난 뒤 저장한다", async () => {
    const { result } = mount();
    let done!: Promise<void>;
    act(() => void (done = result.current.run(() => {
      result.current.edit(v(3));
      throw E_SAVE;
    })));
    await expect(done).rejects.toBe(E_SAVE);
    await tick(300);
    expect(saveMock).toHaveBeenCalledExactlyOnceWith(ID, v(3));
  });

  it("run 이 성공하면 이전 저장 실패(E_SAVE) 표시를 저장됨으로 바꾸고 재시도하지 않는다", async () => {
    saveMock.mockRejectedValueOnce(E_SAVE);
    showStatus();
    const { result } = mount();
    act(() => result.current.edit(v(1)));
    await tick(300);
    expect(screen.getByText(/E_SAVE/)).toBeInTheDocument();
    await act(() => result.current.run(() => "applied"));
    expect(screen.queryByText(/E_SAVE/)).not.toBeInTheDocument();
    expect(screen.getByText(/자동 저장됨/)).toBeInTheDocument();
    await tick(120_000);
    expect(saveMock).toHaveBeenCalledOnce();
  });

  it("저장 중이 아니면 run 은 바로 action 을 실행하고 대기 변경은 저장하지 않는다", async () => {
    const { result } = mount();
    const action = vi.fn();
    act(() => result.current.edit(v(1)));
    await act(() => result.current.run(action));
    expect(action).toHaveBeenCalledOnce();
    await tick(120_000);
    expect(saveMock).not.toHaveBeenCalled();
  });
});
