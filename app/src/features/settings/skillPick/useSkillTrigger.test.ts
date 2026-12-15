// T15.8(규칙): 입력칸 맨 앞 `/`·`$` 부르기 — 거르기·0개면 닫고 글자 유지·↑↓·Enter·Esc·IME 조합 중 무시·고르면 친 글자 지움.
import { beforeAll, describe, expect, it, vi } from "vitest";
import { createElement, useState } from "react";
import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { skills } from "../../../ipc";
import { load } from "../skills/skillsStore";
import { useSkillTrigger } from "./useSkillTrigger";

const m = vi.hoisted(() => ({ list: vi.fn() }));
vi.mock("../../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../../ipc")>()),
  skills: m,
}));

const row = (name: string, over: Partial<skills.SkillRow> = {}): skills.SkillRow => ({
  name,
  title: name,
  description: "",
  when: "manual",
  where: ["generate", "edit"],
  enabled: true,
  builtin: false,
  bodyBytes: 1,
  ...over,
});
const ROWS = [
  row("copy-polish", { title: "Copy polish" }),
  row("sale-copy", { title: "Sale copy" }),
  row("muted", { enabled: false }),
  row("gen-only", { where: ["generate"] }),
];

function Field({ place }: { place: skills.SkillWhere }) {
  const [text, setText] = useState("");
  const [chips, setChips] = useState<string[]>([]);
  const t = useSkillTrigger(place, chips, (name, rest) => {
    setChips((c) => [...c, name]);
    setText(rest);
  });
  const textarea = createElement("textarea", {
    "aria-label": "prompt",
    value: text,
    onChange: (e: { target: HTMLTextAreaElement }) => {
      setText(e.target.value);
      t.scan(e.target);
    },
    onKeyDown: t.onKeyDown,
  });
  const options = t.hits.map((h, i) =>
    createElement("li", { key: h.name, role: "option", "aria-selected": i === t.active }, h.name),
  );
  return createElement("div", null, textarea, createElement("ul", null, options), createElement("p", null, chips.join(",")));
}

const setup = (place: skills.SkillWhere = "generate") => {
  render(createElement(Field, { place }));
  return { box: screen.getByLabelText<HTMLTextAreaElement>("prompt"), user: userEvent.setup() };
};
const shown = () => screen.queryAllByRole("option").map((o) => o.textContent);
const selected = () => screen.getByRole("option", { selected: true }).textContent;

beforeAll(async () => {
  m.list.mockResolvedValue(ROWS);
  await load();
});

describe("useSkillTrigger", () => {
  it("opens on / or $ at the start with enabled skills for this place, in list order", async () => {
    const { box, user } = setup("edit");
    await user.type(box, "/");
    expect(shown()).toEqual(["copy-polish", "sale-copy"]);
    await user.clear(box);
    await user.type(box, "$");
    expect(shown()).toEqual(["copy-polish", "sale-copy"]);
  });

  it("filters by the letters after the trigger, ignoring case", async () => {
    const { box, user } = setup();
    await user.type(box, "/SAL");
    expect(shown()).toEqual(["sale-copy"]);
  });

  it("does not open after other text or once a space follows the query", async () => {
    const { box, user } = setup();
    await user.type(box, "a /sale");
    expect(shown()).toEqual([]);
    await user.clear(box);
    await user.type(box, "/sale ");
    expect(shown()).toEqual([]);
  });

  it("closes with no candidates and keeps the typed text", async () => {
    const { box, user } = setup();
    await user.type(box, "$9.99 sale{Enter}");
    expect(shown()).toEqual([]);
    expect(box.value).toBe("$9.99 sale\n");
    expect(screen.queryByText("sale-copy")).toBeNull();
  });

  it("moves with arrows (wrapping) and picks with Enter, removing only the typed /query", async () => {
    const { box, user } = setup();
    await user.type(box, "spring{Home}/");
    expect(selected()).toBe("copy-polish");
    await user.keyboard("{ArrowUp}");
    expect(selected()).toBe("gen-only");
    await user.keyboard("{ArrowDown}{ArrowDown}");
    expect(selected()).toBe("sale-copy");
    await user.keyboard("{Enter}");
    expect(screen.getByText("sale-copy")).toBeInTheDocument();
    expect(box.value).toBe("spring");
    expect(box.selectionStart).toBe(0);
    expect(shown()).toEqual([]);
  });

  it("does not offer a skill already picked as a chip", async () => {
    const { box, user } = setup();
    await user.type(box, "/sale{Enter}/s");
    expect(shown()).toEqual(["copy-polish"]);
  });

  it("closes with Escape and keeps the typed text", async () => {
    const { box, user } = setup();
    await user.type(box, "/co{Escape}");
    expect(shown()).toEqual([]);
    expect(box.value).toBe("/co");
  });

  it("ignores keys while an IME composition is in progress", async () => {
    const { box, user } = setup();
    await user.type(box, "/");
    fireEvent.keyDown(box, { key: "Enter", isComposing: true });
    fireEvent.keyDown(box, { key: "ArrowDown", isComposing: true });
    expect(selected()).toBe("copy-polish");
    expect(shown()).toHaveLength(3);
  });
});
