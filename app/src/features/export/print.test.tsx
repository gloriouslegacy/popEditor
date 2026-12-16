import { beforeEach, describe, expect, it, vi, type MockInstance } from "vitest";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { AppError, assetUrl, exporter, fonts, log, projects, type ExportPrep, type PrintImage } from "../../ipc";
import { format, formatError } from "../../ui/messages";
import { ExportScreen } from "./index";
import styles from "./Export.module.css";

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  exporter: { prepare: vi.fn(), pickFolder: vi.fn(), run: vi.fn(), openFolder: vi.fn(), printImage: vi.fn() },
  projects: { open: vi.fn() },
  fonts: { list: vi.fn(), layout: vi.fn() },
  log: { error: vi.fn(), warn: vi.fn(), info: vi.fn() },
}));

const printImageMock = vi.mocked(exporter.printImage);
const A = "aaaaaaaaaaaaaaaa";
const KEY = `${"c".repeat(64)}.png`;
const IMG: PrintImage = { key: KEY, widthMm: 80, heightMm: 120 };

const PREP: ExportPrep = {
  name: "가을 정기세일",
  w: 1080,
  h: 1920,
  formats: ["png"],
  dpi: 150,
  jpgQuality: 90,
  folder: { path: "/home/me/문서/popEditor", reverted: false },
  warnings: [],
};

function deferred<T>() {
  let resolve!: (v: T) => void;
  const promise = new Promise<T>((r) => (resolve = r));
  return { promise, resolve };
}

let printSpy: MockInstance<() => void>;

const renderScreen = () => render(<ExportScreen title="출력" projectId={A} navigate={vi.fn()} />);
const printButton = () => screen.findByTestId("print");

beforeEach(() => {
  vi.mocked(exporter.prepare).mockReset().mockResolvedValue(PREP);
  vi.mocked(projects.open).mockReset().mockResolvedValue(null);
  vi.mocked(fonts.list).mockResolvedValue([]);
  printImageMock.mockReset().mockResolvedValue(IMG);
  printSpy = vi.spyOn(window, "print").mockReset().mockImplementation(() => undefined);
});

describe("T9.10 인쇄 화면", () => {
  it("기본은 용지에 맞춤, 안내 줄 없음, 주 버튼은 내보내기 하나", async () => {
    renderScreen();
    expect(await screen.findByTestId("print-fit")).toBeChecked();
    expect(screen.getByTestId("print-actual")).not.toBeChecked();
    expect(screen.queryByTestId("printClipped")).toBeNull();
    const foot = screen.getByTestId("go").parentElement!;
    expect([...foot.querySelectorAll(`.${styles.primary}`)]).toEqual([screen.getByTestId("go")]);
    expect(screen.getByTestId("print")).toHaveClass(styles.btn);
    expect(screen.getByTestId("print")).toHaveTextContent(format("L_EXPORT_PRINT"));
  });

  it("맞춤으로 인쇄하면 그림에 폭 지정 없음", async () => {
    renderScreen();
    await userEvent.click(await printButton());
    const img = await screen.findByTestId("printImg");
    expect(img.style.width).toBe("");
    expect(screen.getByTestId("printArea")).toHaveAttribute("data-mode", "fit");
  });

  it("실제 크기를 고르면 잘림 안내 한 줄, 그림 폭은 mm × 보정", async () => {
    renderScreen();
    await userEvent.click(await screen.findByTestId("print-actual"));
    expect(screen.getByTestId("printClipped")).toHaveTextContent(format("I_EXPORT_PRINT_CLIPPED"));
    await userEvent.click(screen.getByTestId("print"));
    const img = await screen.findByTestId("printImg");
    expect(img.style.width).toBe("75mm");
    expect(screen.getByTestId("printArea")).toHaveAttribute("data-mode", "actual");
  });

  it("printImage → 그림 load 뒤 print 한 번, 돌아오면 오류 표시 없이 버튼 다시 켜짐", async () => {
    renderScreen();
    await userEvent.click(await printButton());
    expect(printImageMock).toHaveBeenCalledExactlyOnceWith(A);
    const img = await screen.findByTestId("printImg");
    expect(img).toHaveAttribute("src", assetUrl("tmp", KEY));
    expect(printSpy).not.toHaveBeenCalled();
    expect(screen.getByTestId("print")).toBeDisabled();
    fireEvent.load(img);
    expect(printSpy).toHaveBeenCalledTimes(1);
    expect(screen.getByTestId("print")).toBeEnabled();
    expect(screen.queryByTestId("printErr")).toBeNull();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("같은 그림으로 다시 인쇄해도 새로 load 뒤 print", async () => {
    renderScreen();
    await userEvent.click(await printButton());
    fireEvent.load(await screen.findByTestId("printImg"));
    await userEvent.click(screen.getByTestId("print"));
    await waitFor(() => expect(printImageMock).toHaveBeenCalledTimes(2));
    await waitFor(() => expect(screen.getByTestId("print")).toBeDisabled());
    fireEvent.load(screen.getByTestId("printImg"));
    expect(printSpy).toHaveBeenCalledTimes(2);
  });

  it("printImage 가 null 이면 print 를 부르지 않고 오류 없음", async () => {
    printImageMock.mockResolvedValue(null);
    renderScreen();
    await userEvent.click(await printButton());
    await waitFor(() => expect(screen.getByTestId("print")).toBeEnabled());
    expect(screen.queryByTestId("printImg")).toBeNull();
    expect(printSpy).not.toHaveBeenCalled();
    expect(screen.queryByTestId("printErr")).toBeNull();
  });

  it.each(["E_FILE_BROKEN", "E_IMAGE_PIXELS", "E_SAVE"])("printImage 거부(%s)면 print 없이 내보내기 오류 자리에 문구", async (code) => {
    const err = new AppError(code, `export_print_image ${code}`, { file: "x.png", path: "/tmp", limit: "100" });
    printImageMock.mockRejectedValue(err);
    renderScreen();
    await userEvent.click(await printButton());
    const shown = await screen.findByTestId("printErr");
    expect(shown).toHaveTextContent(formatError(err));
    expect(within(shown.parentElement!).getByTestId("go")).toBeInTheDocument();
    expect(printSpy).not.toHaveBeenCalled();
    expect(screen.getByTestId("print")).toBeEnabled();
  });

  it("인쇄 중 두 번 눌러도 printImage 한 번", async () => {
    printImageMock.mockReturnValue(deferred<PrintImage | null>().promise);
    renderScreen();
    await userEvent.dblClick(await printButton());
    expect(printImageMock).toHaveBeenCalledTimes(1);
    expect(screen.getByTestId("print")).toBeDisabled();
  });

  it("화면을 떠난 뒤 온 응답은 버림", async () => {
    const pending = deferred<PrintImage | null>();
    printImageMock.mockReturnValue(pending.promise);
    const { unmount } = renderScreen();
    await userEvent.click(await printButton());
    unmount();
    pending.resolve(IMG);
    await pending.promise;
    expect(document.querySelector('[data-testid="printImg"]')).toBeNull();
    expect(printSpy).not.toHaveBeenCalled();
  });

  it("그림을 못 불러오면 경고 로그 한 번, print 없이 버튼 다시 켜짐", async () => {
    vi.mocked(log.warn).mockClear();
    renderScreen();
    await userEvent.click(await printButton());
    fireEvent.error(await screen.findByTestId("printImg"));
    expect(log.warn).toHaveBeenCalledTimes(1);
    expect(printSpy).not.toHaveBeenCalled();
    expect(screen.getByTestId("print")).toBeEnabled();
  });

  it("인쇄 뒤 그림이 남은 채로 화면을 떠나면 인쇄 영역도 사라짐", async () => {
    const { unmount } = renderScreen();
    await userEvent.click(await printButton());
    fireEvent.load(await screen.findByTestId("printImg"));
    expect(document.querySelector('[data-testid="printArea"]')).not.toBeNull();
    unmount();
    expect(document.querySelector('[data-testid="printArea"]')).toBeNull();
  });
});
