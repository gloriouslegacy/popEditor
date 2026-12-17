import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import basic from "../../../shared/fixtures/design/v1/basic.json";
import type { Design, ProjectMeta } from "../../domain";
import { exporter, fonts, projects, type ExportPrep } from "../../ipc";
import { format } from "../../ui/messages";
import { mmSize, tileSize } from "./exportRules";
import { ExportScreen } from "./index";

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  exporter: { prepare: vi.fn(), pickFolder: vi.fn(), run: vi.fn(), openFolder: vi.fn() },
  projects: { open: vi.fn() },
  fonts: { list: vi.fn(), layout: vi.fn() },
  log: { error: vi.fn(), warn: vi.fn(), info: vi.fn() },
}));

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

const design = { ...basic, canvas: { ...basic.canvas, w: 1080, h: 1920 }, elements: [] } as Design;
const opened = (cols: number, rows: number) => ({ meta: { preset: { grid: { cols, rows } } } as ProjectMeta, design });

const renderScreen = () => render(<ExportScreen title="출력" projectId="aaaaaaaaaaaaaaaa" navigate={vi.fn()} />);
const inGroup = async (group: string, id: string) => within(await screen.findByTestId(group)).queryByTestId(id)?.textContent ?? null;
const pdfLine = () => inGroup("quality", "pdfSize");
const realLine = () => inGroup("printGroup", "realSize");

beforeEach(() => {
  vi.mocked(exporter.prepare).mockReset().mockResolvedValue(prep());
  vi.mocked(projects.open).mockReset().mockResolvedValue(opened(2, 2));
  vi.mocked(fonts.list).mockResolvedValue([]);
});

describe("크기 계산", () => {
  it("px·DPI → mm 정수 반올림(.5 는 올림)", () => {
    expect(mmSize(1080, 1920, 150)).toEqual({ w: 183, h: 325 });
    expect(mmSize(1080, 1920, 300)).toEqual({ w: 91, h: 163 });
    expect(mmSize(5, 15, 254)).toEqual({ w: 1, h: 2 });
    expect(mmSize(4, 14, 254)).toEqual({ w: 0, h: 1 });
  });

  it("한 칸 px 은 앞 칸 크기(나머지는 마지막 열·행, 백엔드 region 과 같음)", () => {
    expect(tileSize(1081, 1922, { cols: 2, rows: 2 })).toEqual({ w: 540, h: 961 });
    expect(tileSize(1080, 1920, { cols: 3, rows: 1 })).toEqual({ w: 360, h: 1920 });
  });
});

describe("T21.2 출력 미리보기", () => {
  it("PDF 를 고르면 품질 묶음에 PDF 페이지 mm(이번 DPI), 인쇄 묶음의 실제 크기는 프리셋 DPI", async () => {
    renderScreen();
    const pdf = (w: number, h: number) => format("L_EXPORT_PDF_PAGE", { w, h });
    const real = format("L_EXPORT_REAL_SIZE", { w: 183, h: 325 });
    await waitFor(async () => expect(await pdfLine()).toBe(pdf(183, 325)));
    expect(await realLine()).toBe(real);
    await userEvent.clear(screen.getByTestId("dpi"));
    await userEvent.type(screen.getByTestId("dpi"), "300");
    expect(await pdfLine()).toBe(pdf(91, 163));
    expect(await realLine()).toBe(real);
    await userEvent.clear(screen.getByTestId("dpi"));
    expect(await pdfLine()).toBeNull();
    await userEvent.type(screen.getByTestId("dpi"), "150");
    await userEvent.click(screen.getByTestId("fmt-pdf"));
    expect(await pdfLine()).toBeNull();
    expect(await realLine()).toBe(real);
  });

  it("2×2 분할: 열×행·한 칸 px, 분할 선 켜기·끄기(기본 켬)", async () => {
    renderScreen();
    const split = await screen.findByTestId("split");
    await waitFor(() => expect(split).toHaveTextContent(format("L_EXPORT_GRID", { cols: 2, rows: 2 })));
    expect(split).toHaveTextContent(format("L_EXPORT_TILE", { w: 540, h: 960 }));
    const box = within(split).getByRole("checkbox", { name: format("L_EXPORT_SPLIT_LINES") });
    expect(box).toBeChecked();
    await waitFor(() => expect(screen.getByTestId("splitLines").querySelectorAll("line")).toHaveLength(2));
    await userEvent.click(box);
    expect(screen.queryByTestId("splitLines")).toBeNull();
    await userEvent.click(box);
    expect(screen.getByTestId("splitLines").querySelectorAll("line")).toHaveLength(2);
  });

  it("1×1 이면 분할 선 보기·안내·선 모두 없음", async () => {
    vi.mocked(projects.open).mockResolvedValue(opened(1, 1));
    renderScreen();
    const split = await screen.findByTestId("split");
    expect(split).toHaveTextContent(format("L_EXPORT_GRID", { cols: 1, rows: 1 }));
    expect(within(split).queryByRole("checkbox")).toBeNull();
    expect(split).not.toHaveTextContent(format("I_EXPORT_TILES"));
    expect(screen.queryByTestId("splitLines")).toBeNull();
  });

  it("메타가 없으면(못 엶) 분할 묶음·선 없음, 크기 줄은 prepare 값으로", async () => {
    vi.mocked(projects.open).mockResolvedValue(null);
    renderScreen();
    expect(await realLine()).toBe(format("L_EXPORT_REAL_SIZE", { w: 183, h: 325 }));
    expect(screen.queryByTestId("split")).toBeNull();
    expect(screen.queryByTestId("splitLines")).toBeNull();
  });
});
