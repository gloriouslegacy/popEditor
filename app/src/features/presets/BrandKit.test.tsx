import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { Preset } from "../../domain";
import { AppError, assetUrl, fonts, presets } from "../../ipc";
import { format } from "../../ui/messages";
import { PresetForm } from "./PresetForm";
import { newPreset } from "./presetDraft";

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  presets: { get: vi.fn(), validate: vi.fn(), save: vi.fn(), addLogo: vi.fn() },
  fonts: { list: vi.fn(), listPc: vi.fn(), copyPc: vi.fn(), upload: vi.fn(), remove: vi.fn() },
}));

const getMock = vi.mocked(presets.get);
const validateMock = vi.mocked(presets.validate);
const saveMock = vi.mocked(presets.save);
const addLogoMock = vi.mocked(presets.addLogo);
const listFontsMock = vi.mocked(fonts.list);
const copyPcMock = vi.mocked(fonts.copyPc);
const PC_ID = "0123456789abcdef";
const PC_ROW = format("L_FONT_ROW", { name: "Malgun Gothic", weights: "700" });

const key = (c: string, ext = "png") => `${c.repeat(64)}.${ext}`;
const P1: Preset = { ...newPreset(), id: "p1", name: "본관" };
const withBrand = (b: Partial<Preset["brand"]>): Preset => ({ ...P1, brand: { ...P1.brand, ...b } });
const FAMILIES: fonts.FontFamily[] = [
  { family: "Pretendard", weights: [400, 500, 700, 900], source: "builtin", files: [] },
  { family: "Noto Sans KR", weights: [400, 700], source: "builtin", files: [] },
  { family: "BrandSans", weights: [300, 800], source: "upload", files: [] },
];

const byId = (id: string) => screen.getByTestId(id);
const onError = vi.fn();
const renderForm = async (p: Preset = P1) => {
  getMock.mockResolvedValue(p);
  render(<PresetForm id="p1" onSaved={vi.fn()} onError={onError} onSaving={vi.fn()} disabled={false} top={(save) => save} />);
  await screen.findByTestId("brand");
};
const optionTexts = (id: string) => within(byId(id)).getAllByRole("option").map((o) => o.textContent);
const fontButton = (field: string) => screen.getByRole("button", { name: field });
const pickFont = async (field: string, row: string) => {
  await userEvent.click(fontButton(field));
  await userEvent.click(await screen.findByRole("button", { name: row }));
};

beforeEach(() => {
  vi.clearAllMocks();
  validateMock.mockResolvedValue({ errors: [], warnings: [], fileNameExample: null });
  listFontsMock.mockResolvedValue(FAMILIES);
  vi.mocked(fonts.listPc).mockResolvedValue([{ id: PC_ID, family: "Malgun Gothic", weight: 700, hangul: false, variable: false }]);
});

describe("BrandKit 로고", () => {
  it("업로드하면 키를 logos 에 더하고 assetUrl 로 미리보인다(SVG 도 img)", async () => {
    addLogoMock.mockResolvedValue({ key: key("a", "svg") });
    await renderForm();
    const file = new File(["<svg/>"], "logo.svg", { type: "image/svg+xml" });
    await userEvent.upload(byId("logoFile"), file);
    expect(addLogoMock).toHaveBeenCalledWith(file);
    const img = await within(byId("logos")).findByRole("img");
    expect(img).toHaveAttribute("src", assetUrl("preset", key("a", "svg")));
    expect(img.getAttribute("src")).toBe(`popasset://localhost/preset/${key("a", "svg")}`);
  });

  it("5개면 업로드를 막고, 삭제하면 다시 연다", async () => {
    await renderForm(withBrand({ logos: ["a", "b", "c", "d", "e"].map((c) => key(c)) }));
    expect(within(byId("logos")).getAllByRole("img")).toHaveLength(5);
    expect(byId("logoFile")).toBeDisabled();
    await userEvent.click(byId("logo-del-0"));
    expect(byId("logoFile")).toBeEnabled();
  });

  it("엔티티 SVG 실패(E_FILE_BROKEN + hint)는 로고 구획에 다시 저장 안내와 함께 보인다", async () => {
    addLogoMock.mockRejectedValue(new AppError("E_FILE_BROKEN", "presets_add_logo E_FILE_BROKEN", { file: "e.svg", hint: "I_SVG_RESAVE" }));
    await renderForm();
    await userEvent.upload(byId("logoFile"), new File(["x"], "e.svg"));
    expect(await screen.findByTestId("err-brand.logos")).toHaveTextContent(
      "E_FILE_BROKEN: e.svg: 파일을 읽을 수 없습니다 SVG 1.1 표준(Illustrator '최소' 옵션 등)으로 다시 저장해 주세요",
    );
    expect(onError).not.toHaveBeenCalled();
  });

  it("업로드 중에는 파일 선택을 막는다", async () => {
    let resolve!: (r: presets.LogoResult) => void;
    addLogoMock.mockReturnValue(new Promise((r) => (resolve = r)));
    await renderForm();
    await userEvent.upload(byId("logoFile"), new File(["x"], "a.png"));
    expect(byId("logoFile")).toBeDisabled();
    resolve({ key: key("b") });
    await waitFor(() => expect(byId("logoFile")).toBeEnabled());
  });

  it("로고 업로드 대기 중 색을 추가한 뒤 응답이 와도 색·로고 둘 다 남는다", async () => {
    let resolve!: (r: presets.LogoResult) => void;
    addLogoMock.mockReturnValue(new Promise((r) => (resolve = r)));
    await renderForm();
    await userEvent.upload(byId("logoFile"), new File(["x"], "a.png"));
    await userEvent.type(byId("colorHex"), "#123456");
    await userEvent.click(byId("colorAdd"));
    resolve({ key: key("d") });
    expect(await within(byId("logos")).findByRole("img")).toHaveAttribute("src", assetUrl("preset", key("d")));
    expect(byId("colors")).toHaveTextContent("#123456");
  });
});

describe("BrandKit 색", () => {
  it("형식 밖이면 E_FORMAT 을 바로 보이고 추가를 막는다, 소문자는 받는다", async () => {
    await renderForm();
    await userEvent.type(byId("colorHex"), "#12345");
    expect(byId("err-colorHex")).toHaveTextContent("E_FORMAT: 색 팔레트 형식이 올바르지 않습니다 (#RRGGBB)");
    expect(byId("colorAdd")).toBeDisabled();
    await userEvent.type(byId("colorHex"), "g");
    expect(byId("colorAdd")).toBeDisabled();
    await userEvent.clear(byId("colorHex"));
    await userEvent.type(byId("colorHex"), "#c8102e");
    expect(screen.queryByTestId("err-colorHex")).toBeNull();
    await userEvent.click(byId("colorAdd"));
    expect(byId("colors")).toHaveTextContent("#c8102e");
    expect(byId("colorHex")).toHaveValue("");
  });

  it("12개면 추가를 막는다", async () => {
    await renderForm(withBrand({ colors: Array.from({ length: 12 }, () => "#000000") }));
    await userEvent.type(byId("colorHex"), "#FFFFFF");
    expect(byId("colorAdd")).toBeDisabled();
    await userEvent.click(byId("color-del-3"));
    expect(byId("colorAdd")).toBeEnabled();
  });
});

describe("BrandKit 폰트", () => {
  it("고르기 칸에서 패밀리를 바꾸면 굵기 목록이 따라간다", async () => {
    await renderForm();
    await waitFor(() => expect(optionTexts("titleWeight")).toEqual(["400", "500", "700", "900"]));
    expect(byId("titleWeight")).toHaveValue("700");
    await pickFont("제목 폰트", "BrandSans");
    expect(fontButton("제목 폰트")).toHaveTextContent("BrandSans");
    expect(optionTexts("titleWeight")).toEqual(["300", "800"]);
    expect(byId("titleWeight")).toHaveValue("300");
    await pickFont("본문 폰트", "Noto Sans KR");
    expect(byId("bodyWeight")).toHaveValue("400");
  });

  it("목록에 없는 저장 폰트는 (없음) 으로 값을 유지한다", async () => {
    await renderForm(withBrand({ titleFont: { family: "Gone", weight: 600 }, bodyFont: { family: "Pretendard", weight: 300 } }));
    await waitFor(() => expect(fontButton("제목 폰트")).toHaveTextContent("Gone (없음)"));
    expect(optionTexts("titleWeight")).toEqual(["600 (없음)"]);
    expect(byId("bodyWeight")).toHaveValue("300");
    expect(optionTexts("bodyWeight")[0]).toBe("300 (없음)");
  });

  it("목록 실패는 폰트 구획에 보인다", async () => {
    listFontsMock.mockRejectedValue(new AppError("E_IPC", "fonts_list E_IPC", { cmd: "fonts_list" }));
    await renderForm();
    expect(await screen.findByTestId("err-fonts")).toHaveTextContent(/^E_IPC/);
  });

  it("폰트 표는 없고, 고르기 칸의 내 폰트에 올리면 목록을 다시 읽어 새 패밀리가 나온다", async () => {
    vi.mocked(fonts.upload).mockResolvedValue({ status: "saved", family: "NewSans", weight: 400 });
    await renderForm();
    expect(screen.queryByTestId("fontList")).toBeNull();
    expect(screen.queryByTestId("fontFile")).toBeNull();
    await userEvent.click(fontButton("제목 폰트"));
    listFontsMock.mockResolvedValue([...FAMILIES, { family: "NewSans", weights: [400], source: "upload", files: [] }]);
    await userEvent.upload(byId("fontFile"), new File(["x"], "NewSans.ttf"));
    const mine = screen.getByRole("group", { name: format("L_FONT_GROUP_MINE") });
    expect(await within(mine).findByRole("button", { name: "NewSans" })).toBeTruthy();
    expect(listFontsMock).toHaveBeenCalledTimes(2);
  });

  it("PC 폰트는 고를 때 복사하지 않고, 저장할 때 복사한 값(pcId 없음)으로 저장한 뒤 목록을 다시 읽는다", async () => {
    copyPcMock.mockResolvedValue({ family: "Malgun Gothic", weight: 700 });
    saveMock.mockResolvedValue({ preset: P1, warnings: [] });
    await renderForm();
    await pickFont("본문 폰트", PC_ROW);
    expect(fontButton("본문 폰트")).toHaveTextContent("Malgun Gothic");
    expect(fontButton("본문 폰트")).not.toHaveTextContent("(없음)");
    expect(optionTexts("bodyWeight")).toEqual(["700"]);
    expect(copyPcMock).not.toHaveBeenCalled();
    expect(listFontsMock).toHaveBeenCalledTimes(1);
    await userEvent.click(byId("save"));
    await waitFor(() => expect(saveMock).toHaveBeenCalledTimes(1));
    expect(copyPcMock).toHaveBeenCalledTimes(1);
    expect(copyPcMock).toHaveBeenCalledWith(PC_ID);
    expect(saveMock).toHaveBeenCalledWith(withBrand({ bodyFont: { family: "Malgun Gothic", weight: 700 } }));
    expect(saveMock.mock.calls[0][0].brand.bodyFont).not.toHaveProperty("pcId");
    expect(listFontsMock).toHaveBeenCalledTimes(2);
    expect(listFontsMock.mock.invocationCallOrder[1]).toBeGreaterThan(copyPcMock.mock.invocationCallOrder[0]);
  });

  it("PC 폰트 복사가 실패하면 저장하지 않고 패밀리 이름으로 오류를 보인다", async () => {
    copyPcMock.mockRejectedValue(new AppError("E_FILE_BROKEN", "fonts_copy_pc E_FILE_BROKEN", { file: PC_ID }));
    await renderForm();
    await pickFont("제목 폰트", PC_ROW);
    await userEvent.click(byId("save"));
    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("E_FILE_BROKEN: Malgun Gothic: 파일을 읽을 수 없습니다");
    expect(alert).not.toHaveTextContent(PC_ID);
    expect(saveMock).not.toHaveBeenCalled();
    expect(onError).not.toHaveBeenCalled();
    expect(byId("save")).toBeEnabled();
  });
});

describe("BrandKit 필수 문구", () => {
  it("5개면 추가를 막고, 빈 줄·100자 초과는 바로 오류다", async () => {
    await renderForm(withBrand({ requiredTexts: ["a", "b", "c", "d"] }));
    await userEvent.click(byId("textAdd"));
    expect(byId("textAdd")).toBeDisabled();
    expect(byId("err-text-4")).toHaveTextContent("E_REQUIRED: 필수 문구을(를) 입력하세요");
    expect(byId("save")).toBeDisabled();
    await userEvent.type(byId("text-4"), "가".repeat(101));
    expect(byId("err-text-4")).toHaveTextContent("E_RANGE: 필수 문구은(는) 1~100 사이여야 합니다");
    await userEvent.type(byId("text-4"), "{Backspace}");
    expect(screen.queryByTestId("err-text-4")).toBeNull();
  });

  it("저장하면 brand(로고·색·폰트·문구·위치)가 save 인자에 실린다", async () => {
    addLogoMock.mockResolvedValue({ key: key("c") });
    saveMock.mockResolvedValue({ preset: P1, warnings: [] });
    await renderForm();
    await userEvent.upload(byId("logoFile"), new File(["x"], "a.png"));
    await within(byId("logos")).findByRole("img");
    await userEvent.type(byId("colorHex"), "#1b1b1b");
    await userEvent.click(byId("colorAdd"));
    await pickFont("본문 폰트", "BrandSans");
    await userEvent.click(byId("textAdd"));
    await userEvent.type(byId("text-0"), "봄 세일");
    await userEvent.selectOptions(byId("textPlace"), "besideLogo");
    await userEvent.click(byId("save"));
    expect(saveMock).toHaveBeenCalledWith(
      withBrand({
        logos: [key("c")],
        colors: ["#1b1b1b"],
        bodyFont: { family: "BrandSans", weight: 300 },
        requiredTexts: ["봄 세일"],
        requiredTextPlacement: "besideLogo",
      }),
    );
    expect(copyPcMock).not.toHaveBeenCalled();
  });
});
