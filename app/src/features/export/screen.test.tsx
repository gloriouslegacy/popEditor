import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import basic from "../../../shared/fixtures/design/v1/basic.json";
import type { Design, ProjectMeta, TextLayout } from "../../domain";
import { AppError, exporter, fonts, projects, type ExportDone, type ExportPrep } from "../../ipc";
import { format, formatError } from "../../ui/messages";
import { ExportScreen } from "./index";
import styles from "./Export.module.css";

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  exporter: { prepare: vi.fn(), pickFolder: vi.fn(), run: vi.fn(), openFolder: vi.fn() },
  projects: { open: vi.fn() },
  fonts: { list: vi.fn(), layout: vi.fn() },
  log: { error: vi.fn(), warn: vi.fn(), info: vi.fn() },
}));

const prepareMock = vi.mocked(exporter.prepare);
const runMock = vi.mocked(exporter.run);
const pickMock = vi.mocked(exporter.pickFolder);
const navigate = vi.fn();
const A = "aaaaaaaaaaaaaaaa";
const B = "bbbbbbbbbbbbbbbb";

const prep = (over: Partial<ExportPrep> = {}): ExportPrep => ({
  name: "가을 정기세일",
  w: 1080,
  h: 1920,
  formats: ["png", "pdf"],
  dpi: 150,
  jpgQuality: 90,
  folder: { path: "/home/me/문서/popEditor", reverted: false },
  warnings: [],
  ...over,
});

/** 출력 화면이 읽는 메타 칸(프로젝트 프리셋의 분할)만. */
const meta = (cols = 1, rows = 1) => ({ preset: { grid: { cols, rows } } }) as ProjectMeta;

const DONE: ExportDone = {
  files: [
    { name: "가을 정기세일_본관 1F 세로_1.png", bytes: 2516582 },
    { name: "가을 정기세일_본관 1F 세로_1.jpg", bytes: 800000 },
  ],
  failures: [{ format: "pdf", error: { code: "E_SAVE", message: "export_run E_SAVE", params: { path: "가을 정기세일_본관 1F 세로_1.pdf" } } }],
  designWarnings: [],
  warnings: [
    { code: "W_FONT_FALLBACK", params: { font: "나눔명조" } },
    { code: "W_SVG_TEXT_FONT", params: {} },
    { code: "W_FONT_OUTLINED", params: { font: "제한체" } },
  ],
};

/** 끝내는 시점을 시험이 정하는 Promise. */
function deferred<T>() {
  let resolve!: (v: T) => void;
  const promise = new Promise<T>((r) => (resolve = r));
  return { promise, resolve };
}

const renderScreen = (projectId = A) => render(<ExportScreen title="출력" projectId={projectId} navigate={navigate} />);
/** prepare 와 미리보기 대체 폰트 판정이 끝나 누를 수 있게 된 내보내기 버튼. */
const go = async () => {
  await waitFor(() => expect(screen.getByTestId("go")).toBeEnabled());
  return screen.getByTestId("go");
};

beforeEach(() => {
  prepareMock.mockReset().mockResolvedValue(prep());
  runMock.mockReset().mockResolvedValue(DONE);
  pickMock.mockReset();
  vi.mocked(exporter.openFolder).mockReset().mockResolvedValue();
  vi.mocked(projects.open).mockReset().mockResolvedValue(null);
  vi.mocked(fonts.list).mockResolvedValue([]);
  navigate.mockReset();
});

describe("T9.5 출력 화면", () => {
  it("prepare 가 null 이면 프로젝트 없음 안내", async () => {
    prepareMock.mockResolvedValue(null);
    renderScreen();
    expect(await screen.findByText(format("I_NO_PROJECT"))).toBeInTheDocument();
    expect(screen.queryByTestId("go")).toBeNull();
  });

  it("마지막 폴더가 사라져 되돌렸으면 기본 폴더 경로와 안내", async () => {
    prepareMock.mockResolvedValue(prep({ folder: { path: "/home/me/popEditor", reverted: true } }));
    renderScreen();
    expect(await screen.findByTestId("folderPath")).toHaveTextContent("/home/me/popEditor");
    expect(screen.getByTestId("folderReverted")).toHaveTextContent(format("I_EXPORT_FOLDER_RESET"));
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("가을 정기세일");
  });

  it("형식을 모두 빼면 내보내기 비활성", async () => {
    prepareMock.mockResolvedValue(prep({ formats: ["png"] }));
    renderScreen();
    expect(await go()).toBeEnabled();
    await userEvent.click(screen.getByTestId("fmt-png"));
    expect(screen.getByTestId("go")).toBeDisabled();
    expect(screen.getByTestId("fmtNone")).toBeInTheDocument();
  });

  it("고른 형식이 막힌 PDF 뿐이면 내보내기 비활성", async () => {
    prepareMock.mockResolvedValue(prep({ w: 14401, dpi: 72, formats: ["pdf"] }));
    renderScreen();
    expect(await screen.findByTestId("fmtBlocked")).toBeInTheDocument();
    expect(screen.getByTestId("go")).toBeDisabled();
    await userEvent.click(screen.getByTestId("fmt-png"));
    expect(await go()).toBeEnabled();
  });

  it("시안 경고가 있으면 확인창, 취소면 run 을 부르지 않고 계속이면 부름", async () => {
    prepareMock.mockResolvedValue(prep({ warnings: [{ kind: "safeMargin", id: "e1" }, { kind: "safeMargin", id: "e2" }] }));
    renderScreen();
    await userEvent.click(await go());
    const dialog = screen.getByTestId("warnConfirm");
    expect(within(dialog).getAllByRole("listitem")).toHaveLength(1);
    expect(dialog).toHaveTextContent(format("L_WARN_SAFE_MARGIN"));
    await userEvent.click(within(dialog).getByRole("button", { name: format("L_CANCEL") }));
    expect(screen.queryByTestId("warnConfirm")).toBeNull();
    expect(runMock).not.toHaveBeenCalled();
    await userEvent.click(screen.getByTestId("go"));
    await userEvent.click(screen.getByRole("button", { name: format("L_EXPORT_WARN_GO") }));
    expect(runMock).toHaveBeenCalledExactlyOnceWith(A, ["png", "pdf"], 150, 90);
  });

  it("내보내는 중엔 버튼만 끄고 두 번 눌러도 run 한 번, 막힌 PDF 는 빼고 보냄", async () => {
    const pending = deferred<ExportDone | null>();
    runMock.mockReturnValue(pending.promise);
    prepareMock.mockResolvedValue(prep({ w: 14401, dpi: 72, formats: ["png", "jpg", "pdf"] }));
    renderScreen();
    await userEvent.dblClick(await go());
    expect(runMock).toHaveBeenCalledExactlyOnceWith(A, ["png", "jpg"], 72, 90);
    expect(screen.getByTestId("go")).toBeDisabled();
    expect(screen.getByTestId("go")).toHaveTextContent(format("L_EXPORT_RUNNING"));
    expect(screen.getByTestId("pickFolder")).toBeDisabled();
    expect(screen.getByTestId("dpi")).toBeEnabled();
    pending.resolve(DONE);
    expect(await screen.findByTestId("files")).toBeInTheDocument();
    expect(screen.getByTestId("go")).toBeEnabled();
  });

  it("T21.2 저장 실패: 상자 제목·형식과 경로·안내·다음 행동, 목록 제목 만든 파일 n개, 파일 이름·크기, 출력 경고 3종, 폴더 열기", async () => {
    renderScreen();
    await userEvent.click(await go());
    const files = await screen.findByTestId("files");
    expect(files).toHaveTextContent(format("L_EXPORT_MADE", { n: 2 }));
    expect(files).not.toHaveTextContent(format("L_EXPORT_FILES", { n: 2 }));
    expect(within(files).queryByRole("status")).toBeNull();
    const items = within(screen.getByTestId("savedFiles")).getAllByRole("listitem");
    expect(items[0]).toHaveTextContent("가을 정기세일_본관 1F 세로_1.png");
    expect(items[0]).toHaveTextContent(format("L_SIZE_MB", { n: "2.4" }));
    expect(items[1]).toHaveTextContent(format("L_SIZE_KB", { n: "781" }));
    const box = within(files).getByRole("alert");
    const lines = [...box.querySelectorAll("p, li")].map((el) => el.textContent);
    expect(lines).toEqual([
      format("L_EXPORT_SAVE_FAIL"),
      `${format("L_OUT_PDF")} 가을 정기세일_본관 1F 세로_1.pdf`,
      format("I_EXPORT_SAVE_FAIL_HINT"),
      format("I_EXPORT_SAVE_FAIL_NEXT"),
    ]);
    expect(box).not.toHaveTextContent(format("E_SAVE", DONE.failures[0].error.params));
    const warns = within(screen.getByTestId("outWarnings")).getAllByRole("listitem");
    expect(warns.map((li) => li.textContent)).toEqual([
      format("W_FONT_FALLBACK", { font: "나눔명조" }),
      format("W_SVG_TEXT_FONT"),
      format("W_FONT_OUTLINED", { font: "제한체" }),
    ]);
    await userEvent.click(screen.getByTestId("openDir"));
    expect(exporter.openFolder).toHaveBeenCalledOnce();
  });

  it("run 이 null(프로젝트 사라짐)이면 프로젝트 없음, 거부면 버튼 근처에 오류", async () => {
    runMock.mockRejectedValueOnce(new AppError("E_PATH_TOO_LONG", "export_run E_PATH_TOO_LONG")).mockResolvedValueOnce(null);
    renderScreen();
    await userEvent.click(await go());
    expect(await screen.findByTestId("runErr")).toHaveTextContent(formatError({ code: "E_PATH_TOO_LONG" }));
    await userEvent.click(screen.getByTestId("go"));
    expect(await screen.findByText(format("I_NO_PROJECT"))).toBeInTheDocument();
  });

  it("폴더 고르기 E_FORMAT 은 폴더 줄 아래 문구, 고르면 경로가 바뀜", async () => {
    const params = { field: "L_FIELD_EXPORT_FOLDER", example: "/home" };
    pickMock.mockRejectedValueOnce(new AppError("E_FORMAT", "export_pick_folder E_FORMAT", params));
    pickMock.mockResolvedValueOnce({ path: "/home/me/out", reverted: false });
    renderScreen();
    await userEvent.click(await screen.findByTestId("pickFolder"));
    expect(await screen.findByTestId("folderErr")).toHaveTextContent(formatError({ code: "E_FORMAT", params }));
    expect(screen.getByTestId("folderErr")).toHaveTextContent(format("L_FIELD_EXPORT_FOLDER"));
    await userEvent.click(screen.getByTestId("pickFolder"));
    await waitFor(() => expect(screen.getByTestId("folderPath")).toHaveTextContent("/home/me/out"));
    expect(screen.queryByTestId("folderErr")).toBeNull();
  });

  it("모두 실패(저장 0개)면 목록·폴더 열기 없이 실패 상자와 폴더 바꾸기, 실패가 없으면 저장한 파일 n개만", async () => {
    runMock.mockResolvedValueOnce({ ...DONE, files: [], warnings: [] }).mockResolvedValueOnce({ ...DONE, failures: [] });
    pickMock.mockResolvedValueOnce({ path: "/home/me/out", reverted: false });
    renderScreen();
    await userEvent.click(await go());
    const files = await screen.findByTestId("files");
    expect(files).not.toHaveTextContent(format("L_EXPORT_MADE", { n: 0 }));
    expect(within(files).queryByRole("status")).toBeNull();
    expect(within(files).getByRole("alert")).toHaveTextContent(format("L_EXPORT_SAVE_FAIL"));
    expect(screen.queryByTestId("openDir")).toBeNull();
    await userEvent.click(screen.getByTestId("failFolder"));
    await waitFor(() => expect(screen.getByTestId("folderPath")).toHaveTextContent("/home/me/out"));
    await userEvent.click(screen.getByTestId("go"));
    await waitFor(() => expect(within(screen.getByTestId("files")).getByRole("status")).toHaveTextContent(format("L_EXPORT_FILES", { n: 2 })));
    expect(within(screen.getByTestId("files")).queryByRole("alert")).toBeNull();
    expect(screen.getByTestId("files")).not.toHaveTextContent(format("L_EXPORT_MADE", { n: 2 }));
    expect(screen.queryByTestId("failFolder")).toBeNull();
    expect(screen.getByTestId("openDir")).toBeEnabled();
  });

  it("E_SAVE 가 아닌 실패는 상자에 오류 문구, 안내·다음 행동·폴더 바꾸기 없음", async () => {
    const error = { code: "E_NAME_TOO_LONG", message: "export_run E_NAME_TOO_LONG", params: {} };
    runMock.mockResolvedValueOnce({ ...DONE, failures: [{ format: "pdf", error }] });
    renderScreen();
    await userEvent.click(await go());
    const box = within(await screen.findByTestId("files")).getByRole("alert");
    expect(box).toHaveTextContent(format("L_EXPORT_SAVE_FAIL"));
    expect(box).toHaveTextContent(formatError(error));
    expect(box).not.toHaveTextContent(format("I_EXPORT_SAVE_FAIL_HINT"));
    expect(screen.queryByTestId("failFolder")).toBeNull();
  });

  it("T21.2 오른쪽 묶음은 형식·저장·품질·비디오월 분할·인쇄 순서, 주 버튼은 내보내기 하나", async () => {
    vi.mocked(projects.open).mockResolvedValue({ meta: meta(2, 2), design: { ...basic, elements: [] } as Design });
    renderScreen();
    expect(await screen.findByTestId("split")).toHaveTextContent(format("I_EXPORT_TILES"));
    const groups = screen.getAllByRole("heading", { level: 2 }).map((h) => h.textContent);
    const keys = ["L_PRESET_GROUP_FORMAT", "L_SAVE", "L_EXPORT_GROUP_QUALITY", "L_PRESET_GROUP_SPLIT", "L_EXPORT_PRINT"];
    expect(groups).toEqual(keys.map((k) => format(k)));
    expect([...document.querySelectorAll(`.${styles.primary}`)]).toEqual([screen.getByTestId("go")]);
  });

  it("편집으로 돌아가기는 편집 화면으로", async () => {
    renderScreen();
    await userEvent.click(await screen.findByTestId("back"));
    expect(navigate).toHaveBeenCalledExactlyOnceWith("editor");
  });
});

describe("T9.5 대체 폰트 경고(생성 카드 배지와 같은 판정)", () => {
  const layout = (fallback: boolean): TextLayout => ({ lines: [], contentHeight: 0, fallback }) as TextLayout;
  const layoutMock = vi.mocked(fonts.layout);

  beforeEach(() => {
    vi.mocked(projects.open).mockResolvedValue({ meta: meta(), design: basic as Design });
  });

  it("레이아웃이 오기 전엔 내보내기 비활성, 대체 폰트가 있으면 확인창에 시안 경고와 함께", async () => {
    const pending = deferred<TextLayout[]>();
    layoutMock.mockReset().mockReturnValue(pending.promise);
    prepareMock.mockResolvedValue(prep({ warnings: [{ kind: "requiredMissing", text: "본관 1F" }] }));
    renderScreen();
    await waitFor(() => expect(layoutMock).toHaveBeenCalled());
    expect(screen.getByTestId("go")).toBeDisabled();
    const count = layoutMock.mock.calls[0][0].length;
    pending.resolve(Array.from({ length: count }, (_, i) => layout(i === 0)));
    await waitFor(() => expect(screen.getByTestId("go")).toBeEnabled());
    await userEvent.click(screen.getByTestId("go"));
    const items = within(screen.getByTestId("warnList")).getAllByRole("listitem");
    expect(items.map((li) => li.textContent)).toEqual([format("L_WARN_REQUIRED"), format("L_WARN_FALLBACK")]);
    expect(runMock).not.toHaveBeenCalled();
  });

  it("대체 폰트도 시안 경고도 없으면 확인창 없이 바로 내보냄", async () => {
    layoutMock.mockReset().mockImplementation(async (texts) => texts.map(() => layout(false)));
    // 레이아웃 메모는 앱 전체 하나라 앞 시험의 결과를 다시 쓰지 않게 글자를 바꾼다.
    const fresh = { ...basic, elements: basic.elements.map((e) => (e.kind === "text" ? { ...e, text: `${e.text} 2` } : e)) };
    vi.mocked(projects.open).mockResolvedValue({ meta: meta(), design: fresh as Design });
    renderScreen();
    await waitFor(() => expect(screen.getByTestId("go")).toBeEnabled());
    await userEvent.click(screen.getByTestId("go"));
    expect(screen.queryByTestId("warnConfirm")).toBeNull();
    expect(runMock).toHaveBeenCalledOnce();
  });
});

describe("T9.5 늦은 응답 버림", () => {
  it("다른 프로젝트로 바뀐 뒤 온 prepare 는 버린다", async () => {
    const late = deferred<ExportPrep | null>();
    prepareMock.mockReturnValueOnce(late.promise).mockResolvedValueOnce(prep({ name: "새 프로젝트" }));
    const { rerender } = renderScreen(A);
    rerender(<ExportScreen title="출력" projectId={B} navigate={navigate} />);
    expect(await screen.findByRole("heading", { level: 1, name: "새 프로젝트" })).toBeInTheDocument();
    late.resolve(prep({ name: "옛 프로젝트" }));
    await late.promise;
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("새 프로젝트");
  });

  it("화면을 떠난 뒤 온 run 결과는 반영하지 않는다", async () => {
    const pending = deferred<ExportDone | null>();
    runMock.mockReturnValue(pending.promise);
    const { rerender } = renderScreen(A);
    await userEvent.click(await go());
    rerender(<ExportScreen title="출력" projectId={B} navigate={navigate} />);
    expect(await go()).toBeEnabled();
    pending.resolve(DONE);
    await pending.promise;
    expect(screen.queryByTestId("files")).toBeNull();
  });
});
