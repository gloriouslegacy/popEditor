import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { AppError, fonts, log } from "../../ipc";
import { format } from "../../ui/messages";
import { FontPicker } from "./index";

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  fonts: { list: vi.fn(), listPc: vi.fn(), copyPc: vi.fn(), upload: vi.fn(), remove: vi.fn() },
}));

const uploadMock = vi.mocked(fonts.upload);
const removeMock = vi.mocked(fonts.remove);

const BUILTIN: fonts.FontFamily = { family: "Pretendard", weights: [400, 700], source: "builtin", files: [] };
const BRAND: fonts.FontFamily = { family: "BrandSans", weights: [300, 800], source: "upload", files: [] };

const renderOpen = async (families = [BUILTIN, BRAND]) => {
  const onFontsChanged = vi.fn();
  render(<FontPicker label="title font" value={{ family: "Pretendard", weight: 400 }} families={families} onChange={vi.fn()} onFontsChanged={onFontsChanged} />);
  await userEvent.click(screen.getByRole("button", { name: "title font" }));
  return onFontsChanged;
};
const mine = () => screen.getByRole("group", { name: format("L_FONT_GROUP_MINE") });
const addButton = () => screen.getByRole("button", { name: format("L_FONT_ADD_FILE") });
const delButton = (family: string, weight: number) => screen.getByRole("button", { name: format("L_REMOVE_ITEM", { name: `${family} ${weight}` }) });
const fileInput = () => screen.getByTestId("fontFile");
const ttf = (name = "BrandSans.ttf") => new File(["x"], name);

beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(fonts.listPc).mockResolvedValue([]);
});

describe("MyFonts 묶음", () => {
  it("업로드 폰트 줄에만 굵기별 삭제 단추(이름에 패밀리·굵기), 내장에는 없다", async () => {
    await renderOpen();
    expect(within(mine()).getAllByRole("button", { name: /BrandSans \d+/ })).toHaveLength(2);
    expect(delButton("BrandSans", 300)).toBeInTheDocument();
    expect(delButton("BrandSans", 800)).toBeInTheDocument();
    const builtin = screen.getByRole("group", { name: format("L_FONT_GROUP_BUILTIN") });
    expect(within(builtin).getAllByRole("button")).toHaveLength(1);
  });

  it("내 폰트가 비어도 묶음 제목과 폰트 파일 추가 단추는 보인다", async () => {
    await renderOpen([BUILTIN]);
    expect(mine()).toBeInTheDocument();
    expect(within(mine()).getByRole("button", { name: format("L_FONT_ADD_FILE") })).toBeEnabled();
  });
});

describe("MyFonts 업로드", () => {
  it("업로드하면 upload(file, false) 뒤 onFontsChanged 를 부른다", async () => {
    uploadMock.mockResolvedValue({ status: "saved", family: "BrandSans", weight: 300 });
    const onFontsChanged = await renderOpen();
    const file = ttf();
    await userEvent.upload(fileInput(), file);
    expect(uploadMock).toHaveBeenCalledWith(file, false);
    await waitFor(() => expect(onFontsChanged).toHaveBeenCalledOnce());
  });

  it("T11.3 .woff 는 백엔드 E_FILE_TYPE 을 묶음에 보이고 다시 읽지 않는다", async () => {
    uploadMock.mockRejectedValue(new AppError("E_FILE_TYPE", "fonts_upload E_FILE_TYPE", { file: "a.woff", allowed: "TTF, OTF" }));
    const onFontsChanged = await renderOpen();
    await userEvent.setup({ applyAccept: false }).upload(fileInput(), ttf("a.woff"));
    expect(await within(mine()).findByRole("alert")).toHaveTextContent("E_FILE_TYPE: a.woff: 지원하지 않는 형식입니다 (TTF, OTF)");
    expect(onFontsChanged).not.toHaveBeenCalled();
    expect(screen.getByRole("dialog")).toBeInTheDocument();
  });

  it("30MB 를 넘으면 E_FILE_SIZE 를 묶음에 보인다", async () => {
    uploadMock.mockRejectedValue(new AppError("E_FILE_SIZE", "fonts_upload E_FILE_SIZE", { file: "big.ttf", limit: "30" }));
    const onFontsChanged = await renderOpen();
    await userEvent.upload(fileInput(), ttf("big.ttf"));
    expect(await within(mine()).findByRole("alert")).toHaveTextContent("E_FILE_SIZE: big.ttf: 30MB 를 넘습니다");
    expect(onFontsChanged).not.toHaveBeenCalled();
  });

  it("AppError 가 아닌 실패는 E_IPC 로 바꿔 보이고 ERROR 한 줄", async () => {
    const error = vi.spyOn(log, "error").mockImplementation(() => {});
    uploadMock.mockRejectedValue(new Error("boom"));
    await renderOpen();
    await userEvent.upload(fileInput(), ttf());
    expect(await within(mine()).findByRole("alert")).toHaveTextContent("E_IPC:");
    expect(error).toHaveBeenCalledExactlyOnceWith("fontPick fonts_upload E_IPC");
    error.mockRestore();
  });

  it("conflict 면 덮어쓰기 확인 뒤에만 overwrite 로 다시 보낸다, 확인 중엔 추가를 막는다", async () => {
    uploadMock.mockResolvedValueOnce({ status: "conflict", family: "BrandSans", weight: 300 });
    uploadMock.mockResolvedValueOnce({ status: "saved", family: "BrandSans", weight: 300 });
    const onFontsChanged = await renderOpen();
    const file = ttf();
    await userEvent.upload(fileInput(), file);
    expect(await within(mine()).findByText("BrandSans 300 을(를) 덮어쓸까요?")).toBeInTheDocument();
    expect(addButton()).toBeDisabled();
    expect(fileInput()).toBeDisabled();
    await userEvent.click(screen.getByRole("button", { name: format("L_FONT_OVERWRITE") }));
    expect(uploadMock).toHaveBeenLastCalledWith(file, true);
    await waitFor(() => expect(onFontsChanged).toHaveBeenCalledOnce());
    expect(screen.queryByText("BrandSans 300 을(를) 덮어쓸까요?")).toBeNull();
    expect(screen.getByRole("dialog")).toBeInTheDocument();
  });

  it("덮어쓰기를 취소하면 다시 보내지 않는다", async () => {
    uploadMock.mockResolvedValue({ status: "conflict", family: "BrandSans", weight: 300 });
    await renderOpen();
    await userEvent.upload(fileInput(), ttf());
    await userEvent.click(await screen.findByRole("button", { name: format("L_CANCEL") }));
    expect(uploadMock).toHaveBeenCalledOnce();
    expect(screen.queryByText("BrandSans 300 을(를) 덮어쓸까요?")).toBeNull();
    expect(addButton()).toBeEnabled();
  });

  it("업로드 중에는 추가 단추·파일 칸을 막는다", async () => {
    let resolve!: (r: fonts.FontUploadResult) => void;
    uploadMock.mockReturnValue(new Promise((r) => (resolve = r)));
    await renderOpen();
    await userEvent.upload(fileInput(), ttf());
    expect(addButton()).toBeDisabled();
    expect(fileInput()).toBeDisabled();
    resolve({ status: "saved", family: "BrandSans", weight: 300 });
    await waitFor(() => expect(addButton()).toBeEnabled());
  });

  it("추가 단추는 감춘 파일 칸을 연다", async () => {
    await renderOpen();
    const click = vi.spyOn(fileInput(), "click");
    await userEvent.click(addButton());
    expect(click).toHaveBeenCalledOnce();
  });
});

describe("MyFonts 삭제", () => {
  it("굵기 삭제는 확인 뒤 remove 를 부르고 onFontsChanged, 확인하는 동안 팝업은 열려 있다", async () => {
    removeMock.mockResolvedValue(null);
    const onFontsChanged = await renderOpen();
    await userEvent.click(delButton("BrandSans", 800));
    const ask = await within(mine()).findByText("BrandSans 800 을(를) 삭제할까요?");
    await userEvent.click(ask);
    expect(screen.getByRole("dialog")).toBeInTheDocument();
    expect(removeMock).not.toHaveBeenCalled();
    await userEvent.click(within(mine()).getByRole("button", { name: format("L_REMOVE") }));
    expect(removeMock).toHaveBeenCalledWith("BrandSans", 800);
    await waitFor(() => expect(onFontsChanged).toHaveBeenCalledOnce());
    expect(screen.queryByText("BrandSans 800 을(를) 삭제할까요?")).toBeNull();
    expect(screen.getByRole("dialog")).toBeInTheDocument();
  });

  it("취소하면 remove 를 부르지 않는다", async () => {
    await renderOpen();
    await userEvent.click(delButton("BrandSans", 300));
    await userEvent.click(within(mine()).getByRole("button", { name: format("L_CANCEL") }));
    expect(removeMock).not.toHaveBeenCalled();
    expect(screen.queryByText("BrandSans 300 을(를) 삭제할까요?")).toBeNull();
  });

  it("확인 줄을 취소로 닫으면 포커스가 폰트 파일 추가 단추로 간다", async () => {
    await renderOpen();
    await userEvent.click(delButton("BrandSans", 300));
    await userEvent.click(within(mine()).getByRole("button", { name: format("L_CANCEL") }));
    expect(addButton()).toHaveFocus();
  });

  it("확인 줄을 예로 닫으면 삭제가 끝난 뒤 포커스가 폰트 파일 추가 단추로 간다", async () => {
    removeMock.mockResolvedValue(null);
    await renderOpen();
    await userEvent.click(delButton("BrandSans", 300));
    await userEvent.click(within(mine()).getByRole("button", { name: format("L_REMOVE") }));
    await waitFor(() => expect(addButton()).toHaveFocus());
  });

  it("확인 줄이 열린 동안 Esc 는 확인 줄만 닫고 팝업은 남긴다", async () => {
    await renderOpen();
    await userEvent.click(delButton("BrandSans", 300));
    await userEvent.keyboard("{Escape}");
    expect(screen.queryByText("BrandSans 300 을(를) 삭제할까요?")).toBeNull();
    expect(screen.getByRole("dialog")).toBeInTheDocument();
    expect(addButton()).toHaveFocus();
    expect(removeMock).not.toHaveBeenCalled();
    await userEvent.keyboard("{Escape}");
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("삭제 실패는 묶음에 보이고 다시 읽지 않는다", async () => {
    removeMock.mockRejectedValue(new AppError("E_IO", "fonts_delete E_IO", {}));
    const onFontsChanged = await renderOpen();
    await userEvent.click(delButton("BrandSans", 300));
    await userEvent.click(within(mine()).getByRole("button", { name: format("L_REMOVE") }));
    expect(await within(mine()).findByRole("alert")).toHaveTextContent("E_IO:");
    expect(onFontsChanged).not.toHaveBeenCalled();
  });
});
