import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { AppError, assets, type Imported, type presets } from "../../ipc";
import { GenerateForm } from "./GenerateForm";

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  assets: { import: vi.fn(), clearTmp: vi.fn() },
}));

const importMock = vi.mocked(assets.import);
const clearMock = vi.mocked(assets.clearTmp);
const PRESET: presets.PresetSummary = { id: "p1", name: "본관 1F 세로 DID", w: 1080, h: 1920, orientation: "portrait" };
const user = userEvent.setup({ applyAccept: false });

const keyOf = (name: string) => `${name.charCodeAt(0).toString(16).padStart(2, "0").repeat(32)}.png`;
const ok = (file: File): Imported => ({ key: keyOf(file.name), name: file.name, mime: "image/png", w: 10, h: 10 });
const fileOf = (name: string, size = 1) => {
  const f = new File(["x"], name);
  Object.defineProperty(f, "size", { value: size });
  return f;
};
const broken = (file: string) => new AppError("E_FILE_BROKEN", "assets_import E_FILE_BROKEN", { file });

const onSubmit = vi.fn();
function renderForm() {
  return render(<GenerateForm title="시안 생성" presetList={[PRESET]} presetError={null} onSubmit={onSubmit} />);
}
const upload = (...names: string[]) => user.upload(screen.getByTestId("fileInput"), names.map((n) => fileOf(n)));
const rows = () => screen.queryAllByRole("listitem").map((li) => li.querySelector("span")?.textContent);
const fileErr = () => screen.getByTestId("fileErr");
const go = () => screen.getByRole("button", { name: "시안 만들기" });
/** 첨부 칸의 늘 있는 읽어 주는 영역(status = 진행, alert = 거부·손상 확인). */
const live = (role: "status" | "alert") => within(screen.getByTestId("attachments")).getByRole(role);
const idle = () => waitFor(() => expect(screen.getByRole("button", { name: "파일 추가" })).toBeEnabled());

beforeEach(() => {
  importMock.mockReset();
  importMock.mockImplementation(async (f) => ok(f));
  clearMock.mockReset();
  clearMock.mockResolvedValue(null);
  onSubmit.mockReset();
});

describe("T5.3(화면) 첨부 형식·크기·개수", () => {
  it("형식 밖은 그 파일만 E_FILE_TYPE, 확장자는 대소문자 무시(png·jpg·jpeg·svg·pdf·ai)", async () => {
    renderForm();
    await upload("memo.txt", "A.PNG", "b.JpEg", "c.svg", "d.PDF", "e.ai", "f.jpg", "noext");
    await idle();
    expect(rows()).toEqual(["A.PNG", "b.JpEg", "c.svg", "d.PDF", "e.ai", "f.jpg"]);
    expect(importMock).toHaveBeenCalledTimes(6);
    expect(fileErr().textContent).toBe(
      "E_FILE_TYPE: memo.txt: 지원하지 않는 형식입니다 (png, jpg, svg, pdf, ai)\n" +
        "E_FILE_TYPE: noext: 지원하지 않는 형식입니다 (png, jpg, svg, pdf, ai)",
    );
  });

  it("크기 초과(ipc assets.import 의 E_FILE_SIZE)는 그 파일만 거부하고 나머지는 계속", async () => {
    importMock.mockImplementation(async (f) => {
      if (f.name === "big.png") throw new AppError("E_FILE_SIZE", "assets_import E_FILE_SIZE", { file: f.name, limit: "20" });
      return ok(f);
    });
    renderForm();
    await upload("big.png", "small.jpg");
    await idle();
    expect(rows()).toEqual(["small.jpg"]);
    expect(fileErr()).toHaveTextContent("E_FILE_SIZE: big.png: 20MB 를 넘습니다");
  });

  it("10개를 넘는 파일은 E_TOO_MANY 로 거부하고 백엔드를 부르지 않는다", async () => {
    renderForm();
    await upload(...Array.from({ length: 9 }, (_, i) => `p${i}.png`));
    await idle();
    await upload("p9.png", "p10.png", "p11.png");
    await idle();
    expect(rows()).toHaveLength(10);
    expect(importMock).toHaveBeenCalledTimes(10);
    expect(fileErr().textContent).toBe("E_TOO_MANY: 첨부 파일은(는) 최대 10개입니다");
  });
});

describe("T5.3(화면) 손상 파일 확인", () => {
  const brokenSecond = () =>
    importMock.mockImplementation(async (f) => {
      if (f.name === "bad.ai") throw broken(f.name);
      return ok(f);
    });

  it("E_FILE_BROKEN 이면 멈추고 묻는다 — 빼고 진행하면 남은 파일을 계속 가져온다", async () => {
    brokenSecond();
    renderForm();
    await upload("a.png", "bad.ai", "c.png");
    const ask = await screen.findByTestId("brokenAsk");
    expect(ask).toHaveTextContent("E_FILE_BROKEN: bad.ai: 파일을 읽을 수 없습니다");
    expect(ask).toHaveTextContent("이 파일을 빼고 진행할까요?");
    expect(importMock).toHaveBeenCalledTimes(2);
    expect(go()).toBeDisabled();
    await user.click(screen.getByRole("button", { name: "빼고 진행" }));
    await idle();
    expect(rows()).toEqual(["a.png", "c.png"]);
    expect(screen.queryByTestId("brokenAsk")).not.toBeInTheDocument();
  });

  it("취소하면 남은 파일은 가져오지 않고 손상 파일도 목록에 없다", async () => {
    brokenSecond();
    renderForm();
    await upload("a.png", "bad.ai", "c.png");
    await user.click(await screen.findByRole("button", { name: "취소" }));
    await idle();
    expect(rows()).toEqual(["a.png"]);
    expect(importMock).toHaveBeenCalledTimes(2);
  });

  it("엔티티 SVG(E_FILE_BROKEN + hint)는 다시 저장 안내를 함께 묻는다", async () => {
    importMock.mockRejectedValue(new AppError("E_FILE_BROKEN", "assets_import E_FILE_BROKEN", { file: "e.svg", hint: "I_SVG_RESAVE" }));
    renderForm();
    await upload("e.svg");
    expect(await screen.findByTestId("brokenAsk")).toHaveTextContent("E_FILE_BROKEN: e.svg: 파일을 읽을 수 없습니다 SVG 1.1 표준");
  });
});

describe("목록·제출", () => {
  it("이름·크기를 보이고 빼면 목록과 제출 키에서 사라진다", async () => {
    renderForm();
    await user.upload(screen.getByTestId("fileInput"), [fileOf("coat_model.jpg", 1572864), fileOf("sale_badge.svg", 2048)]);
    await idle();
    expect(screen.getByText("1.5MB")).toBeInTheDocument();
    expect(screen.getByText("2KB")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "coat_model.jpg 빼기" }));
    expect(rows()).toEqual(["sale_badge.svg"]);
    expect(screen.getByRole("button", { name: "파일 추가" })).toHaveFocus();
    await user.type(screen.getByLabelText("프롬프트"), "가을 세일");
    await user.click(go());
    const input = { presetId: "p1", prompt: "가을 세일", count: 3, attachments: [keyOf("sale_badge.svg")], provider: null };
    expect(onSubmit.mock.calls).toEqual([[input, [{ key: keyOf("sale_badge.svg"), name: "sale_badge.svg", mime: "image/png", w: 10, h: 10 }]]]);
  });

  it("PDF 참고만(key null)은 안내하고 제출 키에 넣지 않는다", async () => {
    importMock.mockImplementation(async (f) => (f.name.endsWith(".pdf") ? { key: null, name: f.name, mime: "application/pdf", w: 0, h: 0 } : ok(f)));
    renderForm();
    await upload("작년_가을세일.pdf", "a.png");
    await idle();
    expect(screen.getByText("첫 페이지를 그리지 못해 배경 없이 참고로만 씁니다.")).toBeInTheDocument();
    expect(screen.getByText("참고·배경용")).toBeInTheDocument();
    await user.type(screen.getByLabelText("프롬프트"), "세일");
    await user.click(go());
    expect(onSubmit.mock.calls[0][0].attachments).toEqual([keyOf("a.png")]);
    expect(onSubmit.mock.calls[0][1]).toEqual([ok(fileOf("a.png"))]);
  });

  it("끌어 놓은 파일도 같은 규칙으로 받는다", async () => {
    renderForm();
    fireEvent.drop(screen.getByTestId("attachments"), { dataTransfer: { files: [fileOf("drop.png"), fileOf("x.exe")] } });
    await idle();
    expect(rows()).toEqual(["drop.png"]);
    expect(fileErr()).toHaveTextContent("E_FILE_TYPE: x.exe");
  });

  it("한 번에 하나씩 차례로 올리고, 올리는 동안 파일 추가·만들기를 막는다", async () => {
    let release = () => {};
    importMock.mockImplementationOnce((f) => new Promise((r) => (release = () => r(ok(f)))));
    renderForm();
    await user.type(screen.getByLabelText("프롬프트"), "세일");
    await upload("a.png", "b.png");
    await waitFor(() => expect(live("status")).toHaveTextContent("a.png을(를) 가져오는 중입니다."));
    expect(importMock).toHaveBeenCalledTimes(1);
    expect(screen.getByRole("button", { name: "파일 추가" })).toBeDisabled();
    expect(go()).toBeDisabled();
    release();
    await idle();
    expect(importMock.mock.calls.map(([f]) => f.name)).toEqual(["a.png", "b.png"]);
    expect(go()).toBeEnabled();
  });

  it("화면을 떠나면 tmp 첨부를 비운다", async () => {
    const { unmount } = renderForm();
    expect(clearMock).not.toHaveBeenCalled();
    unmount();
    expect(clearMock).toHaveBeenCalledTimes(1);
  });

  it("가져오는 중에 떠나면 끝난 가져오기의 tmp 파일도 한 번 더 비운다", async () => {
    let release = () => {};
    importMock.mockImplementationOnce((f) => new Promise((r) => (release = () => r(ok(f)))));
    const { unmount } = renderForm();
    await upload("a.png", "b.png");
    unmount();
    expect(clearMock).toHaveBeenCalledTimes(1);
    release();
    await waitFor(() => expect(clearMock).toHaveBeenCalledTimes(2));
    expect(importMock).toHaveBeenCalledTimes(1);
  });
});

describe("포커스·읽어 주는 영역", () => {
  const addBtn = () => screen.getByRole("button", { name: "파일 추가" });

  it("가져오기가 끝나면 포커스가 파일 추가로 간다", async () => {
    renderForm();
    await upload("a.png");
    await waitFor(() => expect(addBtn()).toHaveFocus());
  });

  it("손상 확인 대화를 닫으면 포커스가 파일 추가로 간다", async () => {
    importMock.mockRejectedValue(broken("bad.ai"));
    renderForm();
    await upload("bad.ai");
    await user.click(await screen.findByRole("button", { name: "취소" }));
    await waitFor(() => expect(addBtn()).toHaveFocus());
  });

  it("가져오는 동안 다른 칸(프롬프트)으로 옮긴 포커스는 빼앗지 않는다", async () => {
    let release = () => {};
    importMock.mockImplementationOnce((f) => new Promise((r) => (release = () => r(ok(f)))));
    renderForm();
    await upload("a.png");
    await user.click(screen.getByLabelText("프롬프트"));
    release();
    await idle();
    expect(screen.getByLabelText("프롬프트")).toHaveFocus();
  });

  it("읽어 주는 영역(진행·거부)은 처음부터 비어 있는 채로 있고 내용만 바뀐다", async () => {
    let release = () => {};
    importMock.mockImplementationOnce((f) => new Promise((r) => (release = () => r(ok(f)))));
    renderForm();
    const status = live("status");
    const alert = live("alert");
    expect(status).toBeEmptyDOMElement();
    expect(alert).toBeEmptyDOMElement();
    await upload("a.png", "memo.txt");
    expect(live("status")).toBe(status);
    expect(status).toHaveTextContent("a.png을(를) 가져오는 중입니다.");
    release();
    await idle();
    expect(status).toBeEmptyDOMElement();
    expect(live("alert")).toBe(alert);
    expect(alert).toHaveTextContent("E_FILE_TYPE: memo.txt");
  });
});
