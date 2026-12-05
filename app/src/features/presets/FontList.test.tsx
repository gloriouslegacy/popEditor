import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { AppError, assetUrl, fonts, log, presets } from "../../ipc";
import { PresetForm } from "./PresetForm";
import { newPreset } from "./presetDraft";

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  presets: { get: vi.fn(), validate: vi.fn(), save: vi.fn(), addLogo: vi.fn() },
  fonts: { list: vi.fn(), upload: vi.fn(), remove: vi.fn() },
}));

const listMock = vi.mocked(fonts.list);
const uploadMock = vi.mocked(fonts.upload);
const removeMock = vi.mocked(fonts.remove);

const BUILTIN: fonts.FontFamily[] = [
  {
    family: "Pretendard",
    weights: [400, 700],
    source: "builtin",
    files: [
      { weight: 400, asset: "builtin-fonts/Pretendard-Regular.otf" },
      { weight: 700, asset: "builtin-fonts/Pretendard-Bold.otf" },
    ],
  },
  { family: "Noto Sans KR", weights: [400, 700], source: "builtin", files: [] },
];
const BRAND: fonts.FontFamily = { family: "BrandSans", weights: [300, 800], source: "upload", files: [] };

const byId = (id: string) => screen.getByTestId(id);
const renderForm = async () => {
  vi.mocked(presets.get).mockResolvedValue({ ...newPreset(), id: "p1", name: "본관" });
  render(<PresetForm id="p1" onSaved={vi.fn()} onError={vi.fn()} onSaving={vi.fn()} disabled={false} />);
  await screen.findByTestId("brand");
};
const ttf = (name = "BrandSans.ttf") => new File(["x"], name);

beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(presets.validate).mockResolvedValue({ errors: [], warnings: [], fileNameExample: null });
  listMock.mockResolvedValue(BUILTIN);
});

afterEach(() => vi.unstubAllGlobals());

describe("FontList 목록", () => {
  it("T11.1 내장 2종을 출처 (내장) 과 함께, 업로드 폰트는 (업로드) 와 함께 보인다", async () => {
    listMock.mockResolvedValue([...BUILTIN, BRAND]);
    await renderForm();
    expect(await screen.findByTestId("font-Pretendard")).toHaveTextContent("Pretendard (내장) · 400, 700");
    expect(byId("font-Noto Sans KR")).toHaveTextContent("Noto Sans KR (내장) · 400, 700");
    expect(byId("font-BrandSans")).toHaveTextContent("BrandSans (업로드) · 300, 800");
    expect(within(byId("font-Pretendard")).queryByRole("button")).toBeNull();
    expect(within(byId("font-BrandSans")).getAllByRole("button")).toHaveLength(2);
  });

  it("행 미리보기 글꼴을 FontFace 로 등록한다(내장은 builtin-fonts 파일 이름 URL)", async () => {
    const add = vi.fn();
    const faces: unknown[][] = [];
    vi.stubGlobal("FontFace", function (...args: unknown[]) {
      faces.push(args);
    });
    Object.defineProperty(document, "fonts", { value: { add }, configurable: true });
    await renderForm();
    await waitFor(() => expect(add).toHaveBeenCalledTimes(2));
    expect(faces[0]).toEqual([
      "popfont Pretendard",
      `url(${assetUrl("builtin-fonts", "Pretendard-Regular.otf")})`,
      { weight: "400" },
    ]);
    expect(within(byId("font-Pretendard")).getByText("가나다 Aa")).toHaveStyle({ fontFamily: '"popfont Pretendard"' });
  });

  it("FontFace 등록이 실패해도 목록은 보이고 경고만 남긴다", async () => {
    const warn = vi.spyOn(log, "warn").mockImplementation(() => {});
    vi.stubGlobal("FontFace", function () {
      throw new Error("no FontFace");
    });
    listMock.mockResolvedValue([{ ...BUILTIN[0], files: [{ weight: 500, asset: "builtin-fonts/Pretendard-Medium.otf" }] }]);
    await renderForm();
    expect(await screen.findByTestId("font-Pretendard")).toHaveTextContent("Pretendard (내장)");
    // 자산 키(파일 이름)는 로그에 넣지 않는다(D6-1).
    expect(warn).toHaveBeenCalledExactlyOnceWith("font preview skipped count=1");
    warn.mockRestore();
  });
});

describe("FontList 업로드", () => {
  it("라이선스 안내를 항상 보인다", async () => {
    await renderForm();
    expect(byId("fontLicense")).toHaveTextContent("폰트 라이선스는 사용자 책임");
  });

  it("업로드하면 목록을 다시 읽어 제목·본문 폰트 선택에도 새 패밀리가 나온다", async () => {
    uploadMock.mockResolvedValue({ status: "saved", family: "BrandSans", weight: 300 });
    await renderForm();
    await screen.findByTestId("font-Pretendard");
    listMock.mockResolvedValue([...BUILTIN, BRAND]);
    const file = ttf();
    await userEvent.upload(byId("fontFile"), file);
    expect(uploadMock).toHaveBeenCalledWith(file, false);
    expect(await screen.findByTestId("font-BrandSans")).toBeTruthy();
    expect(within(byId("titleFont")).getAllByRole("option").map((o) => o.textContent)).toContain("BrandSans (업로드)");
    expect(listMock).toHaveBeenCalledTimes(2);
  });

  it("T11.3 .woff 는 백엔드 E_FILE_TYPE 을 업로드 구획에 보인다", async () => {
    uploadMock.mockRejectedValue(new AppError("E_FILE_TYPE", "fonts_upload E_FILE_TYPE", { file: "a.woff", allowed: "TTF, OTF" }));
    await renderForm();
    await userEvent.setup({ applyAccept: false }).upload(byId("fontFile"), ttf("a.woff"));
    expect(await screen.findByTestId("err-fontUpload")).toHaveTextContent("E_FILE_TYPE: a.woff: 지원하지 않는 형식입니다 (TTF, OTF)");
    expect(listMock).toHaveBeenCalledTimes(1);
  });

  it("conflict 면 덮어쓰기 확인 뒤에만 overwrite 로 다시 보낸다", async () => {
    uploadMock.mockResolvedValueOnce({ status: "conflict", family: "BrandSans", weight: 300 });
    uploadMock.mockResolvedValueOnce({ status: "saved", family: "BrandSans", weight: 300 });
    await renderForm();
    const file = ttf();
    await userEvent.upload(byId("fontFile"), file);
    expect(await screen.findByTestId("fontOverwrite")).toHaveTextContent("BrandSans 300 을(를) 덮어쓸까요?");
    expect(byId("fontFile")).toBeDisabled();
    await userEvent.click(byId("fontOverwriteYes"));
    expect(uploadMock).toHaveBeenLastCalledWith(file, true);
    await waitFor(() => expect(listMock).toHaveBeenCalledTimes(2));
    expect(screen.queryByTestId("fontOverwrite")).toBeNull();
  });

  it("덮어쓰기를 취소하면 다시 보내지 않는다", async () => {
    uploadMock.mockResolvedValue({ status: "conflict", family: "BrandSans", weight: 300 });
    await renderForm();
    await userEvent.upload(byId("fontFile"), ttf());
    await userEvent.click(await screen.findByTestId("fontOverwriteNo"));
    expect(uploadMock).toHaveBeenCalledOnce();
    expect(screen.queryByTestId("fontOverwrite")).toBeNull();
    expect(byId("fontFile")).toBeEnabled();
  });

  it("업로드 중에는 파일 선택을 막는다", async () => {
    let resolve!: (r: fonts.FontUploadResult) => void;
    uploadMock.mockReturnValue(new Promise((r) => (resolve = r)));
    await renderForm();
    await userEvent.upload(byId("fontFile"), ttf());
    expect(byId("fontFile")).toBeDisabled();
    resolve({ status: "saved", family: "BrandSans", weight: 300 });
    await waitFor(() => expect(byId("fontFile")).toBeEnabled());
  });
});

describe("FontList 삭제", () => {
  it("업로드 폰트 굵기 삭제는 인라인 확인 뒤 remove 를 부르고 목록을 다시 읽는다", async () => {
    listMock.mockResolvedValue([...BUILTIN, BRAND]);
    removeMock.mockResolvedValue(null);
    await renderForm();
    await userEvent.click(await screen.findByTestId("fontDel-BrandSans-800"));
    expect(byId("fontDel")).toHaveTextContent("BrandSans 800 을(를) 삭제할까요?");
    expect(removeMock).not.toHaveBeenCalled();
    listMock.mockResolvedValue(BUILTIN);
    await userEvent.click(byId("fontDelYes"));
    expect(removeMock).toHaveBeenCalledWith("BrandSans", 800);
    await waitFor(() => expect(screen.queryByTestId("font-BrandSans")).toBeNull());
    expect(screen.queryByTestId("fontDel")).toBeNull();
  });

  it("취소하면 remove 를 부르지 않는다, 내장 폰트에는 삭제 버튼이 없다", async () => {
    listMock.mockResolvedValue([...BUILTIN, BRAND]);
    await renderForm();
    await userEvent.click(await screen.findByTestId("fontDel-BrandSans-300"));
    await userEvent.click(byId("fontDelNo"));
    expect(removeMock).not.toHaveBeenCalled();
    expect(screen.queryByTestId("fontDel-Pretendard-400")).toBeNull();
  });
});
