// T15.8·T21.2(화면): 스킬 팝업(listbox·option 제목+설명·aria-activedescendant, 입력칸 포커스 유지·마우스 고르기·화면 언어 제목·0개면 안 그림)과 칩(`×` 빼기, 키보드).
import { beforeAll, describe, expect, it, vi } from "vitest";
import { useState } from "react";
import { act, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { skills } from "../../../ipc";
import { setLanguage } from "../../../ui/messages";
import { load } from "../skills/skillsStore";
import { SkillChips, SkillPopup, skillComboProps, useSkillTrigger } from "../index";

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
const LONG = "가게 소개 글과 안내문을 우리 매장이 늘 쓰는 친근한 존댓말 말투로 맞추고 어려운 낱말은 쉬운 말로 바꿉니다.";
const ROWS = [
  row("sale-copy", {
    builtin: true,
    title: "",
    titleKey: "L_SKILL_BUILTIN_SALE_COPY_TITLE",
    descriptionKey: "L_SKILL_BUILTIN_SALE_COPY_DESC",
  }),
  row("brand-tone", { title: "우리 매장 말투", description: LONG }),
  row("price-check", { title: "가격 표기 점검" }),
];

function Field({ start = [] }: { start?: string[] }) {
  const [text, setText] = useState("");
  const [chips, setChips] = useState<string[]>(start);
  const t = useSkillTrigger("generate", chips, (name, rest) => {
    setChips((c) => [...c, name]);
    setText(rest);
  });
  return (
    <div>
      <SkillChips names={chips} onRemove={(name) => setChips((c) => c.filter((n) => n !== name))} />
      <textarea
        aria-label="prompt"
        value={text}
        {...skillComboProps(t, "skill-pop")}
        onChange={(e) => {
          setText(e.target.value);
          t.scan(e.target);
        }}
        onKeyDown={t.onKeyDown}
      />
      <SkillPopup trigger={t} id="skill-pop" />
    </div>
  );
}

const setup = (start?: string[]) => {
  render(<Field start={start} />);
  return { box: screen.getByRole<HTMLTextAreaElement>("combobox"), user: userEvent.setup() };
};
const titles = () => screen.queryAllByRole("option").map((o) => o.querySelector("b")?.textContent);
const descriptions = () => screen.queryAllByRole("option").map((o) => o.querySelector("small")?.textContent);
const chipNames = () => screen.queryAllByRole("listitem").map((li) => li.querySelector("span")?.textContent);

beforeAll(async () => {
  m.list.mockResolvedValue(ROWS);
  await load();
});

describe("SkillPopup", () => {
  it("draws a listbox the input points at, and arrow keys move the active option while focus stays in the input", async () => {
    const { box, user } = setup();
    expect(box).toHaveAttribute("aria-expanded", "false");
    expect(box).not.toHaveAttribute("aria-activedescendant");
    expect(box).not.toHaveAttribute("aria-controls");
    await user.type(box, "/");
    const list = screen.getByRole("listbox");
    expect(list).toHaveAttribute("id", "skill-pop");
    expect(box).toHaveAttribute("aria-controls", "skill-pop");
    expect(box).toHaveAttribute("aria-expanded", "true");
    expect(titles()).toEqual(["세일/할인 문구", "우리 매장 말투", "가격 표기 점검"]);
    const active = () => document.getElementById(box.getAttribute("aria-activedescendant") ?? "");
    expect(active()).toHaveAttribute("aria-selected", "true");
    expect(active()?.textContent).toContain("세일/할인 문구");
    await user.keyboard("{ArrowDown}");
    expect(active()?.textContent).toContain("우리 매장 말투");
    expect(screen.getAllByRole("option", { selected: true })).toHaveLength(1);
    expect(box).toHaveFocus();
  });

  it("shows each option as title and description (not the name), the full description as its tooltip", async () => {
    const { box, user } = setup();
    await user.type(box, "/");
    expect(titles()).toEqual(["세일/할인 문구", "우리 매장 말투", "가격 표기 점검"]);
    expect(descriptions()).toEqual(["할인율·기간·조건이 한눈에 보이는 세일 문구를 씁니다.", LONG, undefined]);
    expect(screen.getByText(LONG)).toHaveAttribute("title", LONG);
    expect(screen.queryByText("brand-tone")).toBeNull();
  });

  it("picks with the mouse, keeps the input focused and turns the pick into a chip", async () => {
    const { box, user } = setup();
    await user.type(box, "/price");
    const option = screen.getByRole("option");
    expect(fireEvent.mouseDown(option)).toBe(false);
    await user.click(option);
    expect(screen.queryByRole("listbox")).toBeNull();
    expect(chipNames()).toEqual(["가격 표기 점검"]);
    expect(box.value).toBe("");
    expect(box).toHaveFocus();
  });

  it("shows built-in titles in the screen language", async () => {
    const { box, user } = setup();
    act(() => setLanguage("en"));
    await user.type(box, "/sale");
    expect(titles()).toEqual(["Sale copy"]);
    expect(descriptions()).toEqual(["Writes sale copy that shows the discount, dates, and terms at a glance."]);
  });

  it("draws nothing when there are no candidates", async () => {
    const { box, user } = setup();
    await user.type(box, "$9.99");
    expect(screen.queryByRole("listbox")).toBeNull();
    expect(box).toHaveAttribute("aria-expanded", "false");
    expect(box).not.toHaveAttribute("aria-controls");
    expect(box.value).toBe("$9.99");
  });
});

describe("SkillChips", () => {
  it("draws nothing without chips", () => {
    setup();
    expect(screen.queryByRole("list")).toBeNull();
  });

  it("shows chip titles in pick order and removes one with its × button", async () => {
    const { user } = setup(["price-check", "sale-copy"]);
    expect(screen.getByRole("list", { name: "고른 스킬" })).toBeInTheDocument();
    expect(chipNames()).toEqual(["가격 표기 점검", "세일/할인 문구"]);
    await user.click(screen.getByRole("button", { name: "가격 표기 점검 빼기" }));
    expect(chipNames()).toEqual(["세일/할인 문구"]);
  });

  it("removes a chip from the keyboard", async () => {
    const { user } = setup(["brand-tone"]);
    await user.tab();
    expect(screen.getByRole("button", { name: "우리 매장 말투 빼기" })).toHaveFocus();
    await user.keyboard("{Enter}");
    expect(screen.queryByRole("list")).toBeNull();
  });

  it("names the remove button in the screen language and falls back to the name for a missing skill", () => {
    act(() => setLanguage("en"));
    setup(["sale-copy", "gone"]);
    expect(chipNames()).toEqual(["Sale copy", "gone"]);
    expect(screen.getByRole("button", { name: "Remove gone" })).toBeInTheDocument();
  });
});
