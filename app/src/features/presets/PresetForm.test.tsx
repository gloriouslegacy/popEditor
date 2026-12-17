import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { Preset } from "../../domain";
import { AppError, presets } from "../../ipc";
import { PresetsScreen } from "./index";
import { PresetForm } from "./PresetForm";
import { newPreset } from "./presetDraft";
import { setLanguage } from "../../ui/messages";

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  presets: { list: vi.fn(), get: vi.fn(), validate: vi.fn(), save: vi.fn(), duplicate: vi.fn(), remove: vi.fn() },
  fonts: { list: vi.fn(async () => [{ family: "Pretendard", weights: [400, 700], source: "builtin", files: [] }]) },
}));

const listMock = vi.mocked(presets.list);
const getMock = vi.mocked(presets.get);
const validateMock = vi.mocked(presets.validate);
const saveMock = vi.mocked(presets.save);

const P1: Preset = {
  ...newPreset(),
  id: "p1",
  name: "본관 1F 세로",
  w: 1920,
  h: 1080,
  grid: { cols: 2, rows: 2 },
  outputs: ["png", "pdf"],
  dpi: 150,
  fileNamePattern: "{preset}_{n}",
  safeMargin: { top: 80, bottom: 40, left: 20, right: 10 },
  logoAnchor: "tr",
};
const SUMMARY: presets.PresetSummary = { id: "p1", name: "본관 1F 세로", w: 1920, h: 1080, orientation: "landscape" };
const OK: presets.ValidateResult = { errors: [], warnings: [], fileNameExample: null };
const EXAMPLE = "{p}_본관 1F 세로_1.png";
const TILE = "W_TILE_UNEVEN: 타일 크기가 고르지 않습니다(나머지 px 는 마지막 열·행에 더함)";

const deferred = <T,>() => {
  let resolve!: (v: T) => void;
  const promise = new Promise<T>((r) => (resolve = r));
  return { promise, resolve };
};
const byId = (id: string) => screen.getByTestId(id);
const renderForm = (id = "p1") => render(<PresetForm id={id} onSaved={vi.fn()} onError={vi.fn()} onSaving={vi.fn()} disabled={false} top={(save) => save} />);
/** 입력을 비우고 새 값을 친다. */
const retype = async (id: string, value: string) => {
  await userEvent.clear(byId(id));
  if (value) await userEvent.type(byId(id), value.replace(/[{[]/g, "$&$&"));
};

beforeEach(() => {
  vi.clearAllMocks();
  listMock.mockResolvedValue([SUMMARY]);
  getMock.mockResolvedValue(P1);
  validateMock.mockResolvedValue(OK);
});

describe("PresetForm 채우기", () => {
  it("presets.get 으로 읽은 값으로 칸을 채운다", async () => {
    renderForm();
    expect(await screen.findByTestId("pname")).toHaveValue("본관 1F 세로");
    expect(getMock).toHaveBeenCalledWith("p1");
    expect(byId("w")).toHaveValue("1920");
    expect(byId("h")).toHaveValue("1080");
    expect(byId("orient")).toHaveTextContent("가로");
    expect(byId("cols")).toHaveValue("2");
    expect(byId("out-png")).toBeChecked();
    expect(byId("out-jpg")).not.toBeChecked();
    expect(byId("out-pdf")).toBeChecked();
    expect(byId("dpi")).toHaveValue("150");
    expect(byId("fname")).toHaveValue("{preset}_{n}");
    expect(byId("margin-top")).toHaveValue("80");
    expect(byId("logoPos")).toHaveValue("tr");
  });

  it("새 프리셋은 기본값, 빈 이름은 즉시 E_REQUIRED 이고 저장을 막는다", async () => {
    renderForm("");
    expect(await screen.findByTestId("w")).toHaveValue("1080");
    expect(getMock).not.toHaveBeenCalled();
    expect(byId("h")).toHaveValue("1920");
    expect(byId("orient")).toHaveTextContent("세로");
    expect(byId("out-png")).toBeChecked();
    expect(byId("dpi")).toHaveValue("72");
    expect(byId("fname")).toHaveValue("{project}_{preset}_{n}");
    expect(byId("logoPos")).toHaveValue("none");
    expect(byId("err-name")).toHaveTextContent("E_REQUIRED: 이름을(를) 입력하세요");
    expect(byId("save")).toBeDisabled();
  });

  it("해상도 칩을 누르면 너비·높이와 방향이 바뀐다", async () => {
    renderForm();
    await screen.findByTestId("w");
    await userEvent.click(within(byId("resChips")).getByRole("button", { name: "1080×1080" }));
    expect(byId("w")).toHaveValue("1080");
    expect(byId("h")).toHaveValue("1080");
    expect(byId("orient")).toHaveTextContent("정사각");
  });

  it("처음 화면을 열면 목록 첫 항목을 골라 폼에 채운다", async () => {
    render(<PresetsScreen title="프리셋" />);
    expect(await screen.findByTestId("pname")).toHaveValue("본관 1F 세로");
    expect(getMock).toHaveBeenCalledWith("p1");
    expect(screen.getByRole("button", { name: "본관 1F 세로 · 1920×1080 · 가로" })).toHaveAttribute("aria-pressed", "true");
  });
});

describe("PresetForm 즉시 검사", () => {
  it.each([
    ["w", "너비", "16~16384", "15", "16"],
    ["w", "너비", "16~16384", "16385", "16384"],
    ["cols", "분할 열", "1~8", "0", "1"],
    ["rows", "분할 행", "1~8", "9", "8"],
    ["dpi", "DPI", "72~600", "71", "72"],
    ["dpi", "DPI", "72~600", "601", "600"],
  ])("%s: %s 범위 %s — %s 는 E_RANGE, %s 는 통과", async (testId, label, range, bad, good) => {
    // 너비 16 이면 P1 여백(좌 20)이 상한을 넘으므로 여백 0 으로 본다.
    getMock.mockResolvedValue({ ...P1, safeMargin: newPreset().safeMargin });
    renderForm();
    await screen.findByTestId(testId);
    const errId = `err-${{ cols: "grid.cols", rows: "grid.rows" }[testId] ?? testId}`;
    await retype(testId, bad);
    expect(byId(errId)).toHaveTextContent(`E_RANGE: ${label}은(는) ${range} 사이여야 합니다`);
    expect(byId("save")).toBeDisabled();
    await retype(testId, good);
    expect(screen.queryByTestId(errId)).not.toBeInTheDocument();
    expect(byId("save")).toBeEnabled();
  });
});

describe("PresetForm validate", () => {
  it("입력이 멎으면 300ms 뒤 한 번 validate 하고 파일명 예시를 보인다", async () => {
    renderForm();
    await waitFor(() => expect(validateMock).toHaveBeenCalledTimes(1));
    validateMock.mockResolvedValue({ ...OK, fileNameExample: EXAMPLE });
    await retype("fname", "{project}_{preset}_{n}");
    await waitFor(() => expect(validateMock).toHaveBeenCalledTimes(2));
    expect(await screen.findByText("예시: 봄세일_본관 1F 세로_1.png")).toBeInTheDocument();
    expect(validateMock).toHaveBeenLastCalledWith({ ...P1, fileNamePattern: "{project}_{preset}_{n}" });
    await new Promise((r) => setTimeout(r, 400));
    expect(validateMock).toHaveBeenCalledTimes(2);
  });

  it("en 이면 예시 프로젝트 토큰을 en 문구로 바꿔 보인다", async () => {
    setLanguage("en");
    validateMock.mockResolvedValue({ ...OK, fileNameExample: `${EXAMPLE}-{p}` });
    renderForm();
    expect(await screen.findByText("Example: SpringSale_본관 1F 세로_1.png-SpringSale")).toBeInTheDocument();
  });

  it("오래된 응답은 새 결과를 덮지 않는다", async () => {
    const [older, newer] = [deferred<presets.ValidateResult>(), deferred<presets.ValidateResult>()];
    renderForm();
    await waitFor(() => expect(validateMock).toHaveBeenCalledTimes(1));
    validateMock.mockReturnValueOnce(older.promise).mockReturnValueOnce(newer.promise);
    await userEvent.type(byId("fname"), "a");
    await waitFor(() => expect(validateMock).toHaveBeenCalledTimes(2));
    await userEvent.type(byId("fname"), "b");
    await waitFor(() => expect(validateMock).toHaveBeenCalledTimes(3));
    newer.resolve({ ...OK, fileNameExample: "새.png" });
    expect(await screen.findByText("예시: 새.png")).toBeInTheDocument();
    older.resolve({ ...OK, fileNameExample: "옛.png" });
    await new Promise((r) => setTimeout(r, 50));
    expect(byId("fprev")).toHaveTextContent("예시: 새.png");
  });

  it("백엔드 오류는 해당 칸에, 칸이 없는 오류는 폼 아래에 보인다", async () => {
    validateMock.mockResolvedValue({
      ...OK,
      errors: [
        { code: "E_TOKEN", message: "", params: { field: "fileNamePattern", token: "{x}" } },
        { code: "E_TOO_MANY", message: "", params: { field: "brand.colors", n: "12" } },
      ],
    });
    renderForm();
    expect(await screen.findByTestId("err-fileNamePattern")).toHaveTextContent("E_TOKEN: {x}은(는) 쓸 수 없는 토큰입니다");
    expect(screen.getByRole("alert")).toHaveTextContent("E_TOO_MANY: 색 팔레트은(는) 최대 12개입니다");
  });

  it("경고 W_TILE_UNEVEN 은 보이되 저장을 막지 않는다", async () => {
    validateMock.mockResolvedValue({ ...OK, warnings: [{ code: "W_TILE_UNEVEN", params: {} }] });
    saveMock.mockResolvedValue({ preset: P1, warnings: [] });
    renderForm();
    expect(await screen.findByText(TILE)).toBeInTheDocument();
    expect(byId("save")).toBeEnabled();
    await userEvent.click(byId("save"));
    expect(saveMock).toHaveBeenCalledWith(P1);
  });
});

describe("PresetForm 미리보기", () => {
  it("너비·분할을 바꾸면 viewBox·분할선 수가 따라간다", async () => {
    renderForm();
    await screen.findByTestId("w");
    expect(byId("preview")).toHaveAttribute("viewBox", "0 0 1920 1080");
    expect(screen.getAllByTestId("vline")).toHaveLength(1);
    await retype("w", "3840");
    await retype("cols", "4");
    expect(byId("preview")).toHaveAttribute("viewBox", "0 0 3840 1080");
    expect(screen.getAllByTestId("vline")).toHaveLength(3);
    expect(screen.getAllByTestId("hline")).toHaveLength(1);
  });

  it.each([
    ["w", "abc"],
    ["w", "15"],
    ["cols", ""],
    ["margin-top", "541"],
  ])("%s = %j 이면 빈 상자", async (id, value) => {
    renderForm();
    await screen.findByTestId("w");
    await retype(id, value);
    expect(byId("preview")).not.toHaveAttribute("viewBox");
    expect(screen.queryAllByTestId("vline")).toHaveLength(0);
  });
});

describe("PresetForm 탭", () => {
  const OUT_ERROR = "E_RANGE: DPI은(는) 72~600 사이여야 합니다";
  const selected = () => screen.getByRole("tab", { selected: true });

  it("좌우 화살표로 옆 탭을 열고 포커스를 옮긴다, 양 끝은 이어진다", async () => {
    renderForm();
    await userEvent.click(await screen.findByRole("tab", { name: "해상도·방향" }));
    for (const [key, name] of [
      ["{ArrowRight}", "출력"],
      ["{ArrowLeft}", "해상도·방향"],
      ["{ArrowLeft}", "안전 여백·배치 규칙"],
      ["{ArrowRight}", "해상도·방향"],
    ]) {
      await userEvent.keyboard(key);
      expect(selected()).toHaveAccessibleName(name);
      expect(selected()).toHaveFocus();
    }
  });

  it("탭마다 접근성 이름·선택 표시·패널 연결이 있고, 고른 탭만 Tab 순서에 든다", async () => {
    renderForm();
    await userEvent.click(await screen.findByRole("tab", { name: "출력" }));
    const tabs = within(screen.getByRole("tablist")).getAllByRole("tab");
    expect(tabs.map((t) => t.textContent)).toEqual(["해상도·방향", "출력", "브랜드 킷", "안전 여백·배치 규칙"]);
    for (const t of tabs) {
      const on = t === tabs[1];
      expect(t).toHaveAttribute("aria-selected", String(on));
      expect(t).toHaveAttribute("tabindex", on ? "0" : "-1");
      const panel = document.getElementById(t.getAttribute("aria-controls") ?? "");
      expect(panel).toHaveAttribute("role", "tabpanel");
      expect(panel).toHaveAccessibleName(t.textContent ?? "");
    }
    byId("pname").focus();
    await userEvent.tab();
    expect(tabs[1]).toHaveFocus();
  });

  it("오류가 있는 탭만 아이콘과 접근성 이름으로 알리고, 고치면 사라진다", async () => {
    renderForm();
    await screen.findByTestId("dpi");
    await retype("dpi", "9999");
    const tabs = screen.getAllByRole("tab");
    const marked = () => tabs.filter((t) => t.querySelector("svg"));
    expect(marked()).toEqual([tabs[1]]);
    expect(tabs[1]).toHaveAccessibleName(`출력\n${OUT_ERROR}`);
    expect(tabs[0]).toHaveAccessibleName("해상도·방향");
    await retype("dpi", "72");
    expect(marked()).toEqual([]);
    expect(tabs[1]).toHaveAccessibleName("출력");
  });

  it.each([
    ["w", "해상도·방향"],
    ["dpi", "출력"],
    ["brand.colors", "브랜드 킷"],
    ["safeMargin.top", "안전 여백·배치 규칙"],
  ])("저장 오류의 칸이 %s 이면 %s 탭을 연다", async (field, name) => {
    saveMock.mockRejectedValue(new AppError("E_RANGE", "presets_save E_RANGE", { field, min: "1", max: "2" }));
    renderForm();
    // 열릴 탭과 다른 탭에서 시작한다.
    await userEvent.click(await screen.findByRole("tab", { name: name === "출력" ? "브랜드 킷" : "출력" }));
    await userEvent.click(byId("save"));
    await waitFor(() => expect(selected()).toHaveTextContent(name));
  });

  it("이름 칸의 저장 오류는 보던 탭을 그대로 둔다", async () => {
    saveMock.mockRejectedValue(new AppError("E_DUP_NAME", "presets_save E_DUP_NAME", { field: "name" }));
    renderForm();
    await userEvent.click(await screen.findByRole("tab", { name: "브랜드 킷" }));
    await userEvent.click(byId("save"));
    await screen.findByTestId("err-name");
    expect(selected()).toHaveTextContent("브랜드 킷");
  });
});

describe("PresetForm 저장", () => {
  it("성공하면 목록을 다시 읽고 저장된 id 를 고르고 경고를 보인다", async () => {
    const created: Preset = { ...P1, id: "p5", name: "새 매장" };
    const createdRow: presets.PresetSummary = { ...SUMMARY, id: "p5", name: "새 매장" };
    listMock.mockResolvedValueOnce([SUMMARY]).mockResolvedValue([SUMMARY, createdRow]);
    saveMock.mockResolvedValue({ preset: created, warnings: [{ code: "W_TILE_UNEVEN", params: {} }] });
    getMock.mockImplementation(async (id) => (id === "p5" ? created : P1));
    render(<PresetsScreen title="프리셋" />);
    await screen.findByTestId("pname");
    await userEvent.click(byId("add"));
    await waitFor(() => expect(byId("pname")).toHaveValue(""));
    await userEvent.type(byId("pname"), "새 매장");
    await userEvent.click(byId("save"));
    expect(saveMock).toHaveBeenCalledWith({ ...newPreset(), name: "새 매장" });
    const row = await screen.findByRole("button", { name: "새 매장 · 1920×1080 · 가로" });
    await waitFor(() => expect(row).toHaveAttribute("aria-pressed", "true"));
    expect(listMock).toHaveBeenCalledTimes(2);
    await waitFor(() => expect(byId("pname")).toHaveValue("새 매장"));
  });

  it("저장 성공의 경고를 폼 아래에 보인다", async () => {
    saveMock.mockResolvedValue({ preset: P1, warnings: [{ code: "W_TILE_UNEVEN", params: {} }] });
    renderForm();
    await screen.findByTestId("save");
    await userEvent.click(byId("save"));
    expect(await screen.findByText(TILE)).toBeInTheDocument();
  });

  it("E_DUP_NAME 은 이름 칸에 보인다", async () => {
    saveMock.mockRejectedValue(new AppError("E_DUP_NAME", "presets_save E_DUP_NAME", { field: "name" }));
    renderForm();
    await screen.findByTestId("save");
    await userEvent.click(byId("save"));
    expect(await screen.findByTestId("err-name")).toHaveTextContent("E_DUP_NAME: 같은 이름이 이미 있습니다");
  });

  it("저장 중에는 버튼을 막아 더블클릭해도 save 를 한 번만 부른다", async () => {
    const pending = deferred<presets.SaveResult>();
    saveMock.mockReturnValue(pending.promise);
    renderForm();
    await screen.findByTestId("save");
    await userEvent.dblClick(byId("save"));
    expect(byId("save")).toBeDisabled();
    pending.resolve({ preset: P1, warnings: [] });
    await waitFor(() => expect(byId("save")).toBeEnabled());
    expect(saveMock).toHaveBeenCalledTimes(1);
  });
});
