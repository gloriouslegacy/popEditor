// T15.8(입력칸 배선: 칩 더하기·빼기 뒤 포커스·blur 닫기)·T15.7(합계 초과 → error + 안내 상자) — 생성·수정 입력칸이 함께 쓰는 훅.
import { beforeAll, describe, expect, it, vi } from "vitest";
import { useRef, useState } from "react";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { limits } from "../../../domain";
import type { skills } from "../../../ipc";
import { load } from "../skills/skillsStore";
import { SkillChips } from "./SkillChips";
import { SkillOverAlert } from "./SkillOverAlert";
import { SkillPopup } from "./SkillPopup";
import { useSkillField } from "./useSkillField";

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
const ROWS = [row("copy-polish"), row("huge", { bodyBytes: limits.skillsRequestMaxBytes + 1 })];

function Field({ onOpen }: { onOpen: () => void }) {
  const [text, setText] = useState("");
  const [chips, setChips] = useState<string[]>([]);
  const input = useRef<HTMLTextAreaElement>(null);
  const skill = useSkillField("edit", { chips, onChips: setChips, onText: setText, inputRef: input });
  return (
    <div>
      <SkillChips names={chips} onRemove={skill.remove} />
      <textarea
        ref={input}
        aria-label="prompt"
        value={text}
        {...skill.comboProps}
        onChange={(e) => {
          setText(e.target.value);
          skill.trigger.scan(e.target);
        }}
      />
      <SkillPopup trigger={skill.trigger} id={skill.listId} up />
      <SkillOverAlert error={skill.error} onOpen={onOpen} />
      <button type="button">elsewhere</button>
    </div>
  );
}

const setup = (onOpen = vi.fn()) => {
  render(<Field onOpen={onOpen} />);
  return { box: screen.getByLabelText<HTMLTextAreaElement>("prompt"), user: userEvent.setup() };
};
const chipNames = () => screen.queryAllByRole("listitem").map((li) => li.querySelector("span")?.textContent);

beforeAll(async () => {
  m.list.mockResolvedValue(ROWS);
  await load();
});

describe("useSkillField", () => {
  it("picks a chip and drops the typed /query, and × puts focus back in the input", async () => {
    const { box, user } = setup();
    await user.type(box, "/copy");
    expect(box).toHaveAttribute("role", "combobox");
    expect(box).toHaveAttribute("aria-controls", screen.getByRole("listbox").id);
    await user.keyboard("{Enter}");
    expect(chipNames()).toEqual(["copy-polish"]);
    expect(box).toHaveValue("");
    await user.click(screen.getByRole("button", { name: "elsewhere" }));
    await user.click(screen.getByRole("button", { name: /copy-polish/ }));
    expect(chipNames()).toEqual([]);
    expect(box).toHaveFocus();
  });

  it("closes the popup when the input loses focus", async () => {
    const { box, user } = setup();
    await user.type(box, "/");
    expect(screen.getByRole("listbox")).toBeInTheDocument();
    await user.tab();
    expect(screen.queryByRole("listbox")).toBeNull();
    expect(box).toHaveAttribute("aria-expanded", "false");
  });

  it("shows the over-total alert with an open-settings button only while the chips cannot be sent", async () => {
    const onOpen = vi.fn();
    const { box, user } = setup(onOpen);
    expect(screen.queryByRole("alert")).toBeNull();
    await user.type(box, "/huge");
    await user.keyboard("{Enter}");
    const alert = screen.getByRole("alert");
    expect(alert).toHaveTextContent("E_SKILL_TOTAL");
    await user.click(within(alert).getByRole("button", { name: "설정 열기" }));
    expect(onOpen).toHaveBeenCalledOnce();
    await user.click(screen.getByRole("button", { name: /huge/ }));
    expect(screen.queryByRole("alert")).toBeNull();
  });
});
