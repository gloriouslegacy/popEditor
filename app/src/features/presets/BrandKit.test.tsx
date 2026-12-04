import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { Preset } from "../../domain";
import { AppError, assetUrl, fonts, presets } from "../../ipc";
import { PresetForm } from "./PresetForm";
import { newPreset } from "./presetDraft";

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  presets: { get: vi.fn(), validate: vi.fn(), save: vi.fn(), addLogo: vi.fn() },
  fonts: { list: vi.fn() },
}));

const getMock = vi.mocked(presets.get);
const validateMock = vi.mocked(presets.validate);
const saveMock = vi.mocked(presets.save);
const addLogoMock = vi.mocked(presets.addLogo);
const listFontsMock = vi.mocked(fonts.list);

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
  render(<PresetForm id="p1" onSaved={vi.fn()} onError={onError} onSaving={vi.fn()} disabled={false} />);
  await screen.findByTestId("brand");
};
const optionTexts = (id: string) => within(byId(id)).getAllByRole("option").map((o) => o.textContent);

beforeEach(() => {
  vi.clearAllMocks();
  validateMock.mockResolvedValue({ errors: [], warnings: [], fileNameExample: null });
  listFontsMock.mockResolvedValue(FAMILIES);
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
  it("업로드 폰트는 (업로드) 를 붙이고, 패밀리를 바꾸면 굵기 목록이 따라간다", async () => {
    await renderForm();
    await waitFor(() => expect(optionTexts("titleFont")).toEqual(["Pretendard", "Noto Sans KR", "BrandSans (업로드)"]));
    expect(optionTexts("titleWeight")).toEqual(["400", "500", "700", "900"]);
    expect(byId("titleWeight")).toHaveValue("700");
    await userEvent.selectOptions(byId("titleFont"), "BrandSans");
    expect(optionTexts("titleWeight")).toEqual(["300", "800"]);
    expect(byId("titleWeight")).toHaveValue("300");
    await userEvent.selectOptions(byId("bodyFont"), "Noto Sans KR");
    expect(byId("bodyWeight")).toHaveValue("400");
  });

  it("목록에 없는 저장 폰트는 (없음) 으로 값을 유지한다", async () => {
    await renderForm(withBrand({ titleFont: { family: "Gone", weight: 600 }, bodyFont: { family: "Pretendard", weight: 300 } }));
    await waitFor(() => expect(optionTexts("titleFont")[0]).toBe("Gone (없음)"));
    expect(byId("titleFont")).toHaveValue("Gone");
    expect(optionTexts("titleWeight")).toEqual(["600 (없음)"]);
    expect(byId("bodyWeight")).toHaveValue("300");
    expect(optionTexts("bodyWeight")[0]).toBe("300 (없음)");
  });

  it("목록 실패는 폰트 구획에 보인다", async () => {
    listFontsMock.mockRejectedValue(new AppError("E_IPC", "fonts_list E_IPC", { cmd: "fonts_list" }));
    await renderForm();
    expect(await screen.findByTestId("err-fonts")).toHaveTextContent(/^E_IPC/);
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
    await waitFor(() => expect(optionTexts("bodyFont")).toHaveLength(3));
    await userEvent.selectOptions(byId("bodyFont"), "BrandSans");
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
  });
});
