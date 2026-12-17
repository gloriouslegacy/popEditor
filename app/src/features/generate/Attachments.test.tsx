import { beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { AppError, assets, settings, type Imported, type JobEvent, type presets } from "../../ipc";
import { makeOverview, subConn, subConns } from "../../ipc/overview.testkit";
import { setLanguage } from "../../ui/messages";
import { loadAiOverview } from "../settings";
import { GenerateForm } from "./GenerateForm";
import { replace } from "./resultStore";

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  assets: { import: vi.fn(), retainTmp: vi.fn(), paste: vi.fn() },
  settings: { get: vi.fn() },
}));

// 만들기는 기본 AI 가 있어야 켜진다(F22).
beforeAll(async () => {
  vi.mocked(settings.get).mockResolvedValue(makeOverview({ ...subConns(subConn("claude")), default: "claude" }));
  await loadAiOverview();
});

const importMock = vi.mocked(assets.import);
const retainMock = vi.mocked(assets.retainTmp);
const pasteMock = vi.mocked(assets.paste);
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
function renderForm(busy = false) {
  return render(<GenerateForm title="시안 생성" presetList={[PRESET]} presetError={null} onSubmit={onSubmit} busy={busy} />);
}
/** 입력 카드의 `+`(첨부 메뉴 단추). */
const plus = () => screen.getByRole("button", { name: "사진 첨부" });
/** `+` → 메뉴 항목. */
const pick = async (name: string) => {
  await user.click(plus());
  await user.click(screen.getByRole("menuitem", { name }));
};
/** `+` → 파일에서 추가 → 파일 고르기. */
const uploadFiles = async (files: File[]) => {
  await pick("파일에서 추가…");
  await user.upload(screen.getByTestId("fileInput"), files);
};
const upload = (...names: string[]) => uploadFiles(names.map((n) => fileOf(n)));
const rows = () => screen.queryAllByRole("listitem").map((li) => li.querySelector("span")?.textContent);
const fileErr = () => screen.getByTestId("fileErr");
const go = () => screen.getByRole("button", { name: "시안 만들기" });
/** 첨부 칸의 늘 있는 읽어 주는 영역(status = 진행, alert = 거부·손상 확인). */
const live = (role: "status" | "alert") => within(screen.getByTestId("attachments")).getByRole(role);
const idle = () => waitFor(() => expect(plus()).toHaveAttribute("aria-disabled", "false"));

beforeEach(() => {
  importMock.mockReset();
  importMock.mockImplementation(async (f) => ok(f));
  retainMock.mockReset();
  retainMock.mockResolvedValue(null);
  pasteMock.mockReset();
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
    await uploadFiles([fileOf("coat_model.jpg", 1572864), fileOf("sale_badge.svg", 2048)]);
    await idle();
    expect(screen.getByRole("list", { name: "첨부 사진" })).toBeInTheDocument();
    expect(screen.getByText("1.5MB")).toBeInTheDocument();
    expect(screen.getByText("2KB")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "coat_model.jpg 빼기" }));
    expect(rows()).toEqual(["sale_badge.svg"]);
    expect(plus()).toHaveFocus();
    await user.type(screen.getByLabelText("프롬프트"), "가을 세일");
    await user.click(go());
    const input = { presetId: "p1", prompt: "가을 세일", count: 3, attachments: [keyOf("sale_badge.svg")], provider: "claude", choice: { provider: "claude", model: null, effort: null } };
    expect(onSubmit.mock.calls).toEqual([[input, [{ key: keyOf("sale_badge.svg"), name: "sale_badge.svg", mime: "image/png", w: 10, h: 10 }]]]);
  });

  it.each(["ko", "en"] as const)("%s 크기는 천 단위 쉼표(T14.4)", async (lang) => {
    setLanguage(lang);
    renderForm();
    await user.upload(screen.getByTestId("fileInput"), [fileOf("wide.png", 1_048_000)]);
    expect(await screen.findByText("1,023KB")).toBeInTheDocument();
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

  it("AI 패널 어디에 끌어 놓아도(소개 제안 위) 같은 규칙으로 받는다", async () => {
    renderForm();
    fireEvent.drop(screen.getByTestId("sugg"), { dataTransfer: { files: [fileOf("drop.png"), fileOf("x.exe")] } });
    await idle();
    expect(rows()).toEqual(["drop.png"]);
    expect(fileErr()).toHaveTextContent("E_FILE_TYPE: x.exe");
  });

  it("한 번에 하나씩 차례로 올리고, 올리는 동안 `+`·만들기를 막는다", async () => {
    let release = () => {};
    importMock.mockImplementationOnce((f) => new Promise((r) => (release = () => r(ok(f)))));
    renderForm();
    await user.type(screen.getByLabelText("프롬프트"), "세일");
    await upload("a.png", "b.png");
    await waitFor(() => expect(live("status")).toHaveTextContent("a.png을(를) 가져오는 중입니다."));
    expect(importMock).toHaveBeenCalledTimes(1);
    expect(plus()).toHaveAttribute("aria-disabled", "true");
    await user.click(plus());
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    expect(go()).toBeDisabled();
    release();
    await idle();
    expect(importMock.mock.calls.map(([f]) => f.name)).toEqual(["a.png", "b.png"]);
    expect(go()).toBeEnabled();
  });

  it("T19.5 시안 목록이 없으면 떠날 때 tmp 첨부를 모두 비운다(retainTmp([]))", async () => {
    const { unmount } = renderForm();
    await upload("b.png");
    await idle();
    expect(retainMock).not.toHaveBeenCalled();
    unmount();
    expect(retainMock.mock.calls).toEqual([[[]]]);
  });

  it("가져오는 중에 떠나면 끝난 가져오기의 tmp 파일도 한 번 더 비운다", async () => {
    let release = () => {};
    importMock.mockImplementationOnce((f) => new Promise((r) => (release = () => r(ok(f)))));
    const { unmount } = renderForm();
    await upload("a.png", "b.png");
    unmount();
    expect(retainMock.mock.calls).toEqual([[[]]]);
    release();
    await waitFor(() => expect(retainMock.mock.calls).toEqual([[[]], [[]]]));
    expect(importMock).toHaveBeenCalledTimes(1);
  });
});

describe("포커스·읽어 주는 영역", () => {
  it("`+` 메뉴는 ↑↓ 로 돌고 Esc 면 닫히며 `+` 로 포커스가 돌아온다", async () => {
    renderForm();
    await user.click(plus());
    const items = screen.getAllByRole("menuitem").map((b) => b.textContent);
    expect(items).toEqual(["파일에서 추가…", "클립보드에서 붙여넣기"]);
    expect(screen.getByRole("menuitem", { name: "파일에서 추가…" })).toHaveFocus();
    await user.keyboard("{ArrowDown}");
    expect(screen.getByRole("menuitem", { name: "클립보드에서 붙여넣기" })).toHaveFocus();
    await user.keyboard("{ArrowDown}");
    expect(screen.getByRole("menuitem", { name: "파일에서 추가…" })).toHaveFocus();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    expect(plus()).toHaveFocus();
  });

  it("가져오기가 끝나면 포커스가 `+` 로 간다", async () => {
    renderForm();
    await upload("a.png");
    await waitFor(() => expect(plus()).toHaveFocus());
  });

  it("손상 확인 대화를 닫으면 포커스가 `+` 로 간다", async () => {
    importMock.mockRejectedValue(broken("bad.ai"));
    renderForm();
    await upload("bad.ai");
    await user.click(await screen.findByRole("button", { name: "취소" }));
    await waitFor(() => expect(plus()).toHaveFocus());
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

describe("T5.14(화면) 클립보드 첨부", () => {
  const pasteVia = () => pick("클립보드에서 붙여넣기");
  const prompt = () => screen.getByLabelText("프롬프트");
  const pasted = (p: Partial<assets.Pasted>): assets.Pasted => ({ added: [], errors: [], empty: false, nextIndex: 1, ...p });
  const img = (n: number): Imported => ({ key: keyOf(`${n}`), name: `붙여넣은 이미지 ${n}.png`, mime: "image/png", w: 10, h: 10 });
  /** Ctrl+V 로 오는 paste 이벤트. 기본 동작을 막았으면 false. */
  const ctrlV = (target: Element, text: string) => fireEvent.paste(target, { clipboardData: { getData: (t: string) => (t === "text/plain" ? text : "") } });

  it("`+` → 붙여넣기 → assets_paste(남은 자리, 다음 번호) 한 번, 받은 첨부를 목록에 더하고 번호를 기억한다", async () => {
    pasteMock.mockResolvedValueOnce(pasted({ added: [img(1)], nextIndex: 2 })).mockResolvedValueOnce(pasted({ added: [img(2)], nextIndex: 3 }));
    renderForm();
    await pasteVia();
    await idle();
    expect(rows()).toEqual(["붙여넣은 이미지 1.png"]);
    await pasteVia();
    await idle();
    expect(rows()).toEqual(["붙여넣은 이미지 1.png", "붙여넣은 이미지 2.png"]);
    expect(pasteMock.mock.calls).toEqual([
      [10, 1, "ko"],
      [9, 2, "ko"],
    ]);
    expect(importMock).not.toHaveBeenCalled();
    await user.type(prompt(), "세일");
    await user.click(go());
    expect(onSubmit.mock.calls[0][0].attachments).toEqual([keyOf("1"), keyOf("2")]);
  });

  it("프롬프트 포커스 + 글자 → 명령을 부르지 않고 글자가 붙는다", async () => {
    renderForm();
    await user.click(prompt());
    await user.paste("가을 세일");
    expect(prompt()).toHaveValue("가을 세일");
    expect(pasteMock).not.toHaveBeenCalled();
  });

  it("프롬프트 포커스 + 글자 없음(그림만) → 기본 붙여넣기를 막고 명령", async () => {
    pasteMock.mockResolvedValue(pasted({ added: [img(1)], nextIndex: 2 }));
    renderForm();
    await user.click(prompt());
    expect(ctrlV(prompt(), "")).toBe(false);
    await idle();
    expect(pasteMock).toHaveBeenCalledExactlyOnceWith(10, 1, "ko");
    expect(rows()).toEqual(["붙여넣은 이미지 1.png"]);
    expect(prompt()).toHaveValue("");
  });

  it("다른 곳에 포커스면 글자가 있어도 첨부로", async () => {
    pasteMock.mockResolvedValue(pasted({ empty: true }));
    renderForm();
    await user.click(within(screen.getByTestId("count")).getByRole("button", { name: "2" }));
    expect(ctrlV(document.activeElement as Element, "글자")).toBe(false);
    await idle();
    expect(ctrlV(document.body, "글자")).toBe(false);
    await idle();
    expect(pasteMock).toHaveBeenCalledTimes(2);
  });

  it("체크박스(템플릿 갤러리 등) 포커스 + 글자 → 첨부로", async () => {
    pasteMock.mockResolvedValue(pasted({ empty: true }));
    renderForm();
    const box = document.body.appendChild(Object.assign(document.createElement("input"), { type: "checkbox" }));
    box.focus();
    const prevented = !ctrlV(box, "글자");
    box.remove();
    await idle();
    expect(prevented).toBe(true);
    expect(pasteMock).toHaveBeenCalledTimes(1);
  });

  it("T14.10(화면) 붙여넣는 시점의 화면 언어를 paste 에 넘긴다", async () => {
    pasteMock.mockResolvedValue(pasted({ empty: true }));
    renderForm();
    act(() => setLanguage("en"));
    ctrlV(document.body, "");
    await waitFor(() => expect(pasteMock).toHaveBeenCalledExactlyOnceWith(10, 1, "en"));
  });

  it("붙일 것이 없으면 I_CLIPBOARD_EMPTY 안내를 첨부 오류 자리에", async () => {
    pasteMock.mockResolvedValue(pasted({ empty: true }));
    renderForm();
    await pasteVia();
    await idle();
    expect(fileErr().textContent).toBe("I_CLIPBOARD_EMPTY: 클립보드에 붙일 그림이나 파일이 없습니다");
    expect(rows()).toEqual([]);
  });

  it("파일별 errors 는 맞는 파일은 더하고 거부만 첨부 오류 자리에 formatError 로", async () => {
    const err = { code: "E_FILE_TYPE", message: "assets_paste E_FILE_TYPE", params: { file: "memo.txt", allowed: "png, jpg, svg, pdf, ai" } };
    pasteMock.mockResolvedValue(pasted({ added: [{ ...img(1), name: "a.png" }, { ...img(2), name: "b.jpg" }], errors: [err] }));
    renderForm();
    await pasteVia();
    await idle();
    expect(rows()).toEqual(["a.png", "b.jpg"]);
    expect(fileErr().textContent).toBe("E_FILE_TYPE: memo.txt: 지원하지 않는 형식입니다 (png, jpg, svg, pdf, ai)");
  });

  it("읽기 실패(reject E_CLIPBOARD_READ)는 첨부 오류 자리에, 목록은 그대로", async () => {
    pasteMock.mockRejectedValue(new AppError("E_CLIPBOARD_READ", "assets_paste E_CLIPBOARD_READ"));
    renderForm();
    await upload("a.png");
    await idle();
    await pasteVia();
    await idle();
    expect(fileErr().textContent).toBe("E_CLIPBOARD_READ: 클립보드를 읽지 못했습니다. 다시 시도하세요");
    expect(rows()).toEqual(["a.png"]);
  });

  it("10개가 찬 상태에서는 remaining 0 으로 부른다", async () => {
    pasteMock.mockResolvedValue(pasted({ errors: [{ code: "E_TOO_MANY", message: "m", params: { field: "첨부 파일", n: "10" } }] }));
    renderForm();
    await upload(...Array.from({ length: 10 }, (_, i) => `p${i}.png`));
    await idle();
    await pasteVia();
    await idle();
    expect(pasteMock).toHaveBeenCalledExactlyOnceWith(0, 1, "ko");
    expect(fileErr().textContent).toBe("E_TOO_MANY: 첨부 파일은(는) 최대 10개입니다");
  });

  it("붙여넣는 동안 `+`·만들기를 막고 두 번째 붙여넣기는 무시한다", async () => {
    let release = () => {};
    pasteMock.mockImplementationOnce(() => new Promise((r) => (release = () => r(pasted({ added: [img(1)], nextIndex: 2 })))));
    renderForm();
    await user.type(prompt(), "세일");
    ctrlV(document.body, "");
    ctrlV(document.body, "");
    await waitFor(() => expect(plus()).toHaveAttribute("aria-disabled", "true"));
    expect(go()).toBeDisabled();
    ctrlV(document.body, "");
    expect(pasteMock).toHaveBeenCalledTimes(1);
    release();
    await idle();
    expect(rows()).toEqual(["붙여넣은 이미지 1.png"]);
    expect(pasteMock).toHaveBeenCalledTimes(1);
  });

  it("생성 중 잠금이면 `+` 는 꺼지고 Ctrl+V·끌어 놓기도 첨부하지 않는다", async () => {
    renderForm(true);
    expect(plus()).toBeDisabled();
    ctrlV(document.body, "");
    fireEvent.drop(screen.getByTestId("aiDrop"), { dataTransfer: { files: [fileOf("drop.png")] } });
    await act(async () => {});
    expect(pasteMock).not.toHaveBeenCalled();
    expect(importMock).not.toHaveBeenCalled();
    expect(rows()).toEqual([]);
  });
});

// 시안 목록은 앱 전체 메모리라 비울 수 없어 이 파일 맨 끝에 둔다(앞 시험은 목록 없음을 가정).
describe("T19.5(화면) 떠나도 목록 첨부는 남긴다", () => {
  it("목록이 첨부 a 를 쓸 때 입력칸에 b 를 붙이고 떠나면 retainTmp([a]) 한 번", async () => {
    const a = keyOf("a.png");
    const done = { type: "done", requested: 1, provider: { id: "claude", name: "Claude" }, preset: { name: "p" }, designs: [{}] } as unknown as JobEvent;
    expect(replace(done, [a], [])).toBe(true);
    retainMock.mockClear();
    const { unmount } = renderForm();
    await upload("b.png");
    await idle();
    unmount();
    expect(retainMock.mock.calls).toEqual([[[a]]]);
  });
});
