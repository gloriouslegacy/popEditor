import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { AiOverview, settings } from "../../ipc";
import { makeOverview } from "../../ipc/overview.testkit";

const m = vi.hoisted(() => ({ get: vi.fn(), removeKey: vi.fn(), setModel: vi.fn() }));

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  settings: m,
}));

type Conn = settings.ConnRow;

const conn = (id: settings.KeyConnId, over: Partial<Conn> = {}): Conn => ({
  id,
  group: "key",
  transport: "http",
  state: null,
  lamp: null,
  direct: over.keyLast4 != null,
  keyLast4: null,
  keyLocked: false,
  imageInput: true,
  choice: { model: null, cliDefault: true, effort: "low", models: [`${id}-1`], efforts: ["low", "high"] },
  ...over,
});
const ov = (anthropic: Partial<Conn>, extra: Partial<AiOverview> = {}, google: Partial<Conn> = {}): AiOverview =>
  makeOverview({ conns: [conn("anthropic", anthropic), conn("google", google)], ...extra });

async function open(overview: AiOverview) {
  vi.resetModules();
  const { loadAiOverview, useAiOverview } = await import("./index");
  const { KeyCard } = await import("./KeyCard");
  function Cards() {
    const { overview: o, busy } = useAiOverview();
    if (!o) return null;
    return (
      <ul>
        {o.conns.map((c) => (
          <KeyCard key={c.id} conn={c} busy={busy} locked={o.keyLocked} listFailed={false} />
        ))}
      </ul>
    );
  }
  m.get.mockResolvedValueOnce(overview);
  render(<Cards />);
  await act(() => loadAiOverview());
}

const card = () => within(screen.getByTestId("keyCard_anthropic"));
const more = () => card().getByRole("button", { name: "Anthropic 더 보기" });
/** `⋯` → `키 삭제…` 를 골라 줄 안 확인을 연다. */
async function ask(user: ReturnType<typeof userEvent.setup>) {
  await user.click(more());
  await user.click(screen.getByRole("menuitem", { name: "키 삭제…" }));
  return card().getByRole("group", { name: "Anthropic API 키를 삭제할까요?" });
}

beforeEach(() => {
  Object.values(m).forEach((f) => f.mockReset());
});

describe("T21.2 API 키 카드 — `⋯` 키 삭제 → 줄 안 확인", () => {
  it("한 줄: 이름·API 키·끝 4자리·등록·`⋯`, 확인 줄은 등록·`⋯` 자리를 차지하고 삭제하면 removeKey 1회·등록으로 포커스", async () => {
    const user = userEvent.setup();
    await open(ov({ keyLast4: "a1b2" }));
    expect(card().getByText("API 키")).toBeInTheDocument();
    expect(card().getAllByRole("button").map((b) => b.getAttribute("aria-label"))).toEqual(["Anthropic API 키 등록", "Anthropic 더 보기"]);

    const group = await ask(user);
    expect(group).toHaveTextContent(/^삭제할까요\?삭제취소$/);
    expect(within(group).getByRole("button", { name: "취소" })).toHaveFocus();
    expect(card().queryByRole("button", { name: "Anthropic API 키 등록" })).not.toBeInTheDocument();
    expect(card().queryByRole("button", { name: "Anthropic 더 보기" })).not.toBeInTheDocument();

    m.removeKey.mockResolvedValueOnce(ov({}));
    await user.click(within(group).getByRole("button", { name: "삭제" }));
    expect(m.removeKey).toHaveBeenCalledExactlyOnceWith("anthropic");
    expect(card().queryByRole("group")).not.toBeInTheDocument();
    expect(screen.getByTestId("keyState_anthropic")).toHaveTextContent("키 없음");
    expect(card().getByRole("button", { name: "Anthropic API 키 등록" })).toHaveFocus();
  });

  it("취소·Esc → removeKey 0회, 확인 줄 닫히고 `⋯` 로 포커스, Esc 는 설정 창까지 가지 않음", async () => {
    const user = userEvent.setup();
    await open(ov({ keyLast4: "a1b2" }));
    await user.click(within(await ask(user)).getByRole("button", { name: "취소" }));
    expect(card().queryByRole("group")).not.toBeInTheDocument();
    expect(more()).toHaveFocus();

    const onDoc = vi.fn();
    document.addEventListener("keydown", onDoc);
    await ask(user);
    await user.keyboard("{Escape}");
    document.removeEventListener("keydown", onDoc);
    expect(card().queryByRole("group")).not.toBeInTheDocument();
    expect(more()).toHaveFocus();
    expect(onDoc).not.toHaveBeenCalled();
    expect(m.removeKey).not.toHaveBeenCalled();
  });

  it("키링 잠김: 다른 키가 잠기면 `⋯` 가 열리지 않고, 자기 키가 잠기면 `⋯` 없이 잠금 풀기만", async () => {
    const user = userEvent.setup();
    await open(ov({ keyLast4: "a1b2" }, { keyLocked: true }, { keyLocked: true }));
    expect(more()).toHaveAttribute("aria-disabled", "true");
    await user.click(more());
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    expect(card().queryByRole("group")).not.toBeInTheDocument();

    const google = within(screen.getByTestId("keyCard_google"));
    expect(google.getAllByRole("button").map((b) => b.getAttribute("aria-label"))).toEqual(["Google 잠금 풀기"]);
    expect(m.removeKey).not.toHaveBeenCalled();
  });
});
