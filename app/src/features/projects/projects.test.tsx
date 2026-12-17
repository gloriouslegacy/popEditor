import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import noted from "../../../shared/fixtures/design/v1/image-note.json";
import { AppError, fonts, log, projects, type ListItem, type Opened } from "../../ipc";
import type { Design, Preset, ProjectMeta } from "../../domain";
import { ProjectsScreen } from "./index";
import { nameError } from "./RenameDialog";

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  projects: { list: vi.fn(), rename: vi.fn(), remove: vi.fn(), open: vi.fn() },
  fonts: { list: vi.fn(), layout: vi.fn() },
  log: { error: vi.fn(), warn: vi.fn(), info: vi.fn() },
}));

const listMock = vi.mocked(projects.list);
const renameMock = vi.mocked(projects.rename);
const removeMock = vi.mocked(projects.remove);
const openMock = vi.mocked(projects.open);
const navigate = vi.fn();

const meta = (id: string, name: string, updatedAt = "2026-12-04T09:42:10+09:00"): ProjectMeta =>
  ({ v: 1, id, name, updatedAt, createdAt: updatedAt, preset: { name: "본관 1F 세로 DID" } as Preset }) as ProjectMeta;
const A = "aaaaaaaaaaaaaaaa";
const B = "bbbbbbbbbbbbbbbb";
const BROKEN = "cccccccccccccccc";
const SALE: ListItem = { id: A, meta: meta(A, "가을 정기세일") };
const BROKEN_ITEM: ListItem = { id: BROKEN, meta: null };

const renderScreen = () => render(<ProjectsScreen title="프로젝트" navigate={navigate} />);
const card = (id: string) => screen.findByTestId(`proj-${id}`);
/** 카드의 더 보기(⋯) 단추 — 이름 변경·삭제는 그 메뉴 안(F21). */
const more = (el: HTMLElement) => within(el).getByRole("button", { name: /더 보기$/ });
const pick = async (id: string, item: string) => {
  const c = await card(id);
  await userEvent.click(more(c));
  await userEvent.click(within(c).getByRole("menuitem", { name: item }));
};

beforeEach(() => {
  listMock.mockReset();
  renameMock.mockReset();
  removeMock.mockReset();
  navigate.mockReset();
  vi.mocked(log.error).mockClear();
  openMock.mockReset().mockImplementation(async (id) => ({ meta: meta(id, "가을 정기세일"), design: noted as Design }));
  vi.mocked(fonts.list).mockResolvedValue([]);
  vi.mocked(fonts.layout).mockReset().mockImplementation(async (texts) => texts.map(() => ({ lines: [], contentHeight: 0, fallback: false })));
});

describe("F10 썸네일", () => {
  const thumb = async (id: string) => within(await card(id)).getByTestId("thumb");
  /** 차례로 여는 호출이 모두 끝나고 그 결과가 화면에 반영될 때까지. */
  const settled = async (calls: number) => {
    await waitFor(() => expect(openMock).toHaveBeenCalledTimes(calls));
    await Promise.all(openMock.mock.results.map((r) => (r.value as Promise<unknown>).catch(() => null)));
  };

  it("카드가 projects.open 결과를 DesignView 로 그린다", async () => {
    listMock.mockResolvedValue([SALE]);
    renderScreen();
    const art = await within(await thumb(A)).findByRole("img", { hidden: true, name: "가을 정기세일" });
    expect(art).toHaveAttribute("viewBox", "0 0 1080 1920");
    expect(openMock).toHaveBeenCalledExactlyOnceWith(A);
    expect(within(screen.getByTestId("projList")).getByTestId("open")).toHaveAccessibleName(/^가을 정기세일/);
  });

  it("이미지 설명(aiNote)은 썸네일 DOM 에 없다", async () => {
    listMock.mockResolvedValue([SALE]);
    renderScreen();
    const t = await thumb(A);
    await within(t).findByRole("img", { hidden: true });
    expect(t.innerHTML).not.toContain("빨간 운동화 정면");
  });

  it("손상 프로젝트는 아이콘, 열지 않는다", async () => {
    listMock.mockResolvedValue([SALE, BROKEN_ITEM]);
    renderScreen();
    await settled(1);
    expect(openMock).toHaveBeenCalledExactlyOnceWith(A);
    expect((await thumb(BROKEN)).querySelector("svg")).toHaveAttribute("viewBox", "0 0 16 16");
  });

  it.each([
    ["열기 실패", () => openMock.mockRejectedValue(new AppError("E_FILE_READ", "projects_open E_FILE_READ"))],
    ["사라진 프로젝트(null)", () => openMock.mockResolvedValue(null)],
  ])("%s → 회색 자리 그대로, 화면 로그 없음", async (_, arrange) => {
    arrange();
    listMock.mockResolvedValue([SALE]);
    renderScreen();
    await settled(1);
    expect(await thumb(A)).toBeEmptyDOMElement();
    expect(log.error).not.toHaveBeenCalled();
  });

  it("앞 카드 열기가 실패해도 다음 카드가 차례대로 열려 그려진다", async () => {
    openMock.mockRejectedValueOnce(new AppError("E_FILE_READ", "projects_open E_FILE_READ"));
    listMock.mockResolvedValue([SALE, { id: B, meta: meta(B, "봄 세일") }]);
    renderScreen();
    await within(await thumb(B)).findByRole("img", { hidden: true, name: "봄 세일" });
    expect(openMock.mock.calls).toEqual([[A], [B]]);
    expect(await thumb(A)).toBeEmptyDOMElement();
  });

  it("한 번에 하나씩 열고, 화면을 떠난 뒤 온 응답은 버리며 남은 카드는 열지 않는다", async () => {
    let answer: (v: Opened) => void = () => {};
    openMock.mockImplementationOnce(() => new Promise((ok) => (answer = ok)));
    listMock.mockResolvedValue([SALE, { id: B, meta: meta(B, "봄 세일") }]);
    const { unmount } = renderScreen();
    await card(B);
    await waitFor(() => expect(openMock).toHaveBeenCalledExactlyOnceWith(A));
    unmount();
    answer({ meta: meta(A, "가을 정기세일"), design: noted as Design });
    await new Promise((r) => setTimeout(r, 0));
    expect(openMock).toHaveBeenCalledOnce();
    expect(fonts.layout).not.toHaveBeenCalled();
  });
});

describe("ProjectsScreen 목록", () => {
  it("이름·프리셋 이름·수정 시각을 보이고, 새 시안 만들기는 생성 화면으로", async () => {
    listMock.mockResolvedValue([SALE]);
    renderScreen();
    const c = await card(A);
    expect(c).toHaveTextContent("가을 정기세일");
    expect(c).toHaveTextContent("본관 1F 세로 DID");
    expect(c).toHaveTextContent("2026. 12. 4. 오전 9:42 수정");
    await userEvent.click(screen.getByRole("button", { name: "새 시안 만들기" }));
    expect(navigate).toHaveBeenCalledWith("generate");
  });

  it("빈 목록이면 안내를 보인다", async () => {
    listMock.mockResolvedValue([]);
    renderScreen();
    expect(await screen.findByRole("heading", { name: "프로젝트가 없습니다." })).toBeInTheDocument();
  });

  it("목록 읽기 실패 → 문구와 다시 불러오기, 누르면 다시 읽는다", async () => {
    listMock.mockRejectedValueOnce({ code: "E_FILE_READ", message: "", params: {} }).mockResolvedValueOnce([SALE]);
    renderScreen();
    expect(await screen.findByRole("alert")).toHaveTextContent("프로젝트 목록을 불러오지 못했습니다.");
    await userEvent.click(screen.getByRole("button", { name: "다시 불러오기" }));
    expect(await card(A)).toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });
});

describe("T10.3 손상 격리", () => {
  it('손상 프로젝트는 "열 수 없음"·열기 비활성·삭제만, 다른 프로젝트는 정상으로 열린다', async () => {
    listMock.mockResolvedValue([SALE, BROKEN_ITEM]);
    renderScreen();
    const broken = await card(BROKEN);
    expect(broken).toHaveTextContent("열 수 없음");
    expect(within(broken).getByTestId("open")).toBeDisabled();
    await userEvent.click(more(broken));
    expect(within(broken).queryByRole("menuitem", { name: "이름 바꾸기" })).not.toBeInTheDocument();
    expect(within(broken).getByRole("menuitem", { name: "삭제" })).toBeEnabled();
    await userEvent.keyboard("{Escape}");

    const ok = await card(A);
    await userEvent.click(within(ok).getByTestId("open"));
    expect(navigate).toHaveBeenCalledExactlyOnceWith("editor", A);
  });

  it("손상 프로젝트도 확인창 뒤 삭제할 수 있다", async () => {
    listMock.mockResolvedValue([BROKEN_ITEM]);
    removeMock.mockResolvedValue(null);
    renderScreen();
    await pick(BROKEN, "삭제");
    await userEvent.click(within(screen.getByTestId("delDlg")).getByRole("button", { name: "삭제" }));
    expect(removeMock).toHaveBeenCalledExactlyOnceWith(BROKEN);
  });
});

describe("T10.4 같은 이름 2개", () => {
  const twins: ListItem[] = [
    { id: A, meta: meta(A, "봄 세일") },
    { id: B, meta: meta(B, "봄 세일", "2026-12-03T17:15:00+09:00") },
  ];

  it("따로 보이고 각각 그 id 로 열린다", async () => {
    listMock.mockResolvedValue(twins);
    renderScreen();
    await userEvent.click(within(await card(B)).getByTestId("open"));
    await userEvent.click(within(await card(A)).getByTestId("open"));
    expect(navigate.mock.calls).toEqual([
      ["editor", B],
      ["editor", A],
    ]);
    expect(within(screen.getByTestId("projList")).getAllByRole("listitem")).toHaveLength(2);
  });

  it("두 번째만 이름을 바꾸고 목록을 다시 읽는다", async () => {
    listMock.mockResolvedValueOnce(twins).mockResolvedValueOnce([twins[0], { id: B, meta: meta(B, "봄 세일 2관") }]);
    renameMock.mockResolvedValue(meta(B, "봄 세일 2관"));
    renderScreen();
    await pick(B, "이름 바꾸기");
    const input = within(screen.getByTestId("renameDlg")).getByLabelText("프로젝트 이름");
    expect(input).toHaveValue("봄 세일");
    await userEvent.clear(input);
    await userEvent.type(input, "  봄 세일 2관 ");
    await userEvent.click(screen.getByRole("button", { name: "저장" }));
    expect(renameMock).toHaveBeenCalledExactlyOnceWith(B, "봄 세일 2관");
    expect(await card(B)).toHaveTextContent("봄 세일 2관");
    expect(screen.queryByTestId("renameDlg")).not.toBeInTheDocument();
    expect(listMock).toHaveBeenCalledTimes(2);
  });
});

describe("T10.5 삭제 확인(화면)", () => {
  it("확인 문구를 보이고, 취소면 지우지 않고, 삭제를 눌러야 projects.remove 후 다시 읽는다", async () => {
    listMock.mockResolvedValueOnce([SALE]).mockResolvedValueOnce([]);
    removeMock.mockResolvedValue(null);
    renderScreen();
    const del = more(await card(A));
    await pick(A, "삭제");
    const dlg = screen.getByTestId("delDlg");
    expect(dlg).toHaveTextContent("가을 정기세일");
    expect(dlg).toHaveTextContent("프로젝트를 삭제합니다.");
    expect(dlg).toHaveTextContent("내보낸 파일은 지우지 않습니다.");
    await userEvent.click(within(dlg).getByRole("button", { name: "취소" }));
    expect(removeMock).not.toHaveBeenCalled();
    expect(del).toHaveFocus();

    await pick(A, "삭제");
    await userEvent.click(within(screen.getByTestId("delDlg")).getByRole("button", { name: "삭제" }));
    expect(removeMock).toHaveBeenCalledExactlyOnceWith(A);
    expect(await screen.findByRole("heading", { name: "프로젝트가 없습니다." })).toBeInTheDocument();
    expect(screen.queryByTestId("delDlg")).not.toBeInTheDocument();
  });

  const TWIN_B: ListItem = { id: B, meta: meta(B, "봄 세일") };
  const openOf = (id: string) => () => within(screen.getByTestId(`proj-${id}`)).getByTestId("open");
  const moreOf = (id: string) => () => more(screen.getByTestId(`proj-${id}`));
  it.each([
    ["다음 카드 열기", [SALE, TWIN_B], A, openOf(B)],
    ["이전 카드 열기(마지막을 지움)", [SALE, TWIN_B], B, openOf(A)],
    ["다음 손상 카드의 더 보기", [SALE, BROKEN_ITEM], A, moreOf(BROKEN)],
    ["새 시안 만들기(카드 없음)", [SALE], A, () => screen.getByTestId("newProj")],
  ])("삭제 뒤 포커스 → %s", async (_, before, gone, target) => {
    listMock.mockResolvedValueOnce(before).mockResolvedValueOnce(before.filter((it) => it.id !== gone));
    removeMock.mockResolvedValue(null);
    renderScreen();
    await pick(gone, "삭제");
    await userEvent.click(within(screen.getByTestId("delDlg")).getByRole("button", { name: "삭제" }));
    await waitFor(() => expect(screen.queryByTestId(`proj-${gone}`)).not.toBeInTheDocument());
    await waitFor(() => expect(target()).toHaveFocus());
  });

  it("삭제 실패 → 창 안 삭제 버튼 근처에 원인, 창은 그대로", async () => {
    listMock.mockResolvedValue([SALE]);
    removeMock.mockRejectedValue({ code: "E_FILE_WRITE", message: "", params: {} });
    renderScreen();
    await pick(A, "삭제");
    const dlg = screen.getByTestId("delDlg");
    await userEvent.click(within(dlg).getByRole("button", { name: "삭제" }));
    expect(await within(dlg).findByRole("alert")).toHaveTextContent("E_FILE_WRITE");
    expect(within(dlg).getByRole("button", { name: "삭제" })).toBeEnabled();
  });
});

describe("이름 변경 오류", () => {
  const openRename = async () => {
    listMock.mockResolvedValue([SALE]);
    renderScreen();
    await pick(A, "이름 바꾸기");
    return within(screen.getByTestId("renameDlg")).getByLabelText("프로젝트 이름");
  };

  it.each([
    ["   ", "E_REQUIRED: 프로젝트 이름을(를) 입력하세요"],
    ["가을/세일", "E_FILENAME: 파일명에 쓸 수 없는 문자가 있습니다"],
    ["con.txt", "E_FILENAME: 파일명에 쓸 수 없는 문자가 있습니다"],
  ])("%j → 칸 옆에 %s, 저장 안 함, 넣은 값 유지", async (value, text) => {
    const input = await openRename();
    await userEvent.clear(input);
    await userEvent.type(input, value);
    await userEvent.click(screen.getByRole("button", { name: "저장" }));
    expect(screen.getByRole("alert")).toHaveTextContent(text);
    expect(input).toHaveAttribute("aria-invalid", "true");
    expect(input).toHaveValue(value);
    expect(renameMock).not.toHaveBeenCalled();
  });

  it("백엔드 E_FILENAME 거부도 칸 옆에, 그 밖 실패(E_SAVE)는 저장 버튼 근처에", async () => {
    renameMock
      .mockRejectedValueOnce({ code: "E_FILENAME", message: "", params: {} })
      .mockRejectedValueOnce({ code: "E_SAVE", message: "", params: { path: "project.json" } });
    const input = await openRename();
    await userEvent.click(screen.getByRole("button", { name: "저장" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("E_FILENAME");
    expect(input).toHaveAttribute("aria-invalid", "true");
    await userEvent.click(screen.getByRole("button", { name: "저장" }));
    await waitFor(() => expect(screen.getByRole("alert")).toHaveTextContent("E_SAVE"));
    expect(input).not.toHaveAttribute("aria-invalid");
    expect(input).toHaveValue("가을 정기세일");
  });

  it("Esc 로 닫고 저장하지 않는다", async () => {
    await openRename();
    await userEvent.keyboard("{Escape}");
    expect(screen.queryByTestId("renameDlg")).not.toBeInTheDocument();
    expect(renameMock).not.toHaveBeenCalled();
  });
});

describe("nameError(백엔드 rename 과 같은 규칙)", () => {
  it.each([
    ["가을 세일", null],
    ["a".repeat(60), null],
    ["a".repeat(61), "E_RANGE"],
    ["세일.", "E_FILENAME"],
    ["세일 ", null], // trim 뒤 판정
    ["COM1", "E_FILENAME"],
    ["COM10", null],
    ["lpt² .png", "E_FILENAME"],
    ["탭\t중간", "E_FILENAME"],
    [`폭${String.fromCodePoint(0x200b)}없음`, "E_FILENAME"],
  ])("%j → %s", (name, code) => {
    expect(nameError(name)?.code ?? null).toBe(code);
  });
});
