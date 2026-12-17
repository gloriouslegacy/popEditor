import { describe, expect, it, vi } from "vitest";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { settings } from "../../../ipc";
import { ModelMenu } from "./ModelMenu";

// m-b 는 낮음·보통만, m-c 는 강도 없음, 나머지는 연결 공통 강도. 설정값 = 첫 모델(http null)·높음.
const CHOICE: settings.ModelChoice = {
  model: null,
  cliDefault: false,
  effort: "high",
  models: ["m-a", "m-b", "m-c", "m-d", "m-e"],
  efforts: ["low", "medium", "high", "xhigh", "max"],
  shorts: { "m-a": "Alpha", "m-b": "Beta", "m-c": "Gamma", "m-d": "Delta", "m-e": "Epsilon" },
  effortsByModel: { "m-b": ["low", "medium"], "m-c": [] },
};

type Value = { model: string | null; effort: settings.Effort | null };

function setup(value: Value = { model: null, effort: null }, choice = CHOICE) {
  const fn = { onPick: vi.fn(), onClose: vi.fn() };
  render(<ModelMenu choice={choice} value={value} {...fn} />);
  return { ...fn, user: userEvent.setup() };
}

const main = () => screen.getByRole("menu", { name: "모델·추론 강도" });
const subMenu = (name: string) => screen.getByRole("menu", { name });
const radios = (el: HTMLElement) => within(el).getAllByRole("menuitemradio").filter((b) => b.closest("[role=menu]") === el);
const checked = (el: HTMLElement) => radios(el).filter((b) => b.getAttribute("aria-checked") === "true").map((b) => b.textContent);
const effortRow = () => screen.getByRole("menuitem", { name: /^추론 강도/ });
const moreRow = () => screen.getByRole("menuitem", { name: /^더 많은 모델/ });

describe("ModelMenu (T21.10)", () => {
  it("모델 앞 4개는 짧은 이름만(ID 숨김), 값 null 이면 설정값 모델에 ✓, 맨 아래 이번 요청에만", () => {
    setup();
    expect(within(main()).getByRole("group", { name: "모델" })).toBeInTheDocument();
    expect(radios(main()).map((b) => b.textContent)).toEqual(["Alpha", "Beta", "Gamma", "Delta"]);
    expect(main().textContent).not.toContain("m-a");
    expect(checked(main())).toEqual(["Alpha"]);
    expect(within(main()).getByRole("separator")).toBeInTheDocument();
    expect(main()).not.toContainElement(screen.getByText("이번 요청에만 적용됩니다."));
  });

  it("cli 기본값(cliDefault·설정 모델 null)이면 앞 4개·더 많은 모델 어디에도 ✓ 없음", async () => {
    const { user } = setup(undefined, { ...CHOICE, cliDefault: true });
    expect(checked(main())).toEqual([]);
    await user.click(moreRow());
    expect(checked(subMenu("더 많은 모델"))).toEqual([]);
  });

  it("더 많은 모델 하위에서 고르면 닫고 맞춘 강도와 함께 onPick", async () => {
    const { user, onPick, onClose } = setup({ model: "m-a", effort: "xhigh" }, { ...CHOICE, effortsByModel: { "m-e": ["low", "high"] } });
    await user.click(moreRow());
    await user.click(within(subMenu("더 많은 모델")).getByRole("menuitemradio", { name: "Epsilon" }));
    expect(onClose).toHaveBeenCalledTimes(1);
    expect(onPick).toHaveBeenCalledExactlyOnceWith({ model: "m-e", effort: "high" });
  });

  it("더 많은 모델 하위에서 ←·Esc 는 하위만 닫고 부모 줄로", async () => {
    const { user, onClose } = setup();
    moreRow().focus();
    await user.keyboard("{ArrowRight}");
    expect(radios(subMenu("더 많은 모델"))[0]).toHaveFocus();
    await user.keyboard("{ArrowLeft}");
    expect(screen.queryByRole("menu", { name: "더 많은 모델" })).toBeNull();
    expect(moreRow()).toHaveFocus();
    await user.keyboard("{ArrowRight}{Escape}");
    expect(screen.queryByRole("menu", { name: "더 많은 모델" })).toBeNull();
    expect(moreRow()).toHaveFocus();
    expect(onClose).not.toHaveBeenCalled();
  });

  it("더 많은 모델은 5개 이상일 때만, 하위 메뉴에 나머지·그 줄에 고른 모델 이름", async () => {
    const { user } = setup({ model: "m-e", effort: null });
    expect(checked(main())).toEqual([]);
    expect(moreRow()).toHaveTextContent("Epsilon");
    await user.click(moreRow());
    expect(checked(subMenu("더 많은 모델"))).toEqual(["Epsilon"]);
  });

  it("모델 4개면 더 많은 모델 줄 없음", () => {
    setup(undefined, { ...CHOICE, models: CHOICE.models.slice(0, 4) });
    expect(screen.queryByRole("menuitem", { name: /^더 많은 모델/ })).toBeNull();
  });

  it("키보드: 열면 ✓ 줄, ↓ 다음 줄, → 하위 첫 항목, ← 부모 줄, Esc 는 하위만 닫고 다시 Esc 는 onClose", async () => {
    const { user, onClose } = setup();
    expect(radios(main())[0]).toHaveFocus();
    await user.keyboard("{ArrowDown}");
    expect(radios(main())[1]).toHaveFocus();
    effortRow().focus();
    await user.keyboard("{ArrowRight}");
    expect(effortRow()).toHaveAttribute("aria-expanded", "true");
    expect(radios(subMenu("추론 강도"))[0]).toHaveFocus();
    await user.keyboard("{ArrowDown}");
    expect(radios(subMenu("추론 강도"))[1]).toHaveFocus();
    await user.keyboard("{ArrowLeft}");
    expect(screen.queryByRole("menu", { name: "추론 강도" })).toBeNull();
    expect(effortRow()).toHaveFocus();
    await user.keyboard("{ArrowRight}{Escape}");
    expect(screen.queryByRole("menu", { name: "추론 강도" })).toBeNull();
    expect(effortRow()).toHaveFocus();
    expect(onClose).not.toHaveBeenCalled();
    await user.keyboard("{Escape}");
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("키보드 Enter: 하위 강도 고르면 닫고 그 모델·강도로 onPick", async () => {
    const { user, onPick, onClose } = setup();
    effortRow().focus();
    await user.keyboard("{ArrowRight}{Enter}");
    expect(onClose).toHaveBeenCalledTimes(1);
    expect(onPick).toHaveBeenCalledExactlyOnceWith({ model: "m-a", effort: "low" });
  });
});

describe("ModelMenu 강도 (T18.5)", () => {
  it("강도 하위 메뉴에는 그 모델이 지원하는 것만, 값 null 이면 맞춘 값에 ✓", async () => {
    const { user } = setup({ model: "m-b", effort: null });
    expect(effortRow()).toHaveTextContent("보통");
    await user.click(effortRow());
    const sub = subMenu("추론 강도");
    expect(radios(sub).map((b) => b.textContent)).toEqual(["낮음", "보통"]);
    expect(checked(sub)).toEqual(["보통"]);
  });

  it("연결 공통 강도 모델은 다섯 단계 모두, 설정 강도에 ✓", async () => {
    const { user } = setup();
    await user.click(effortRow());
    const sub = subMenu("추론 강도");
    expect(radios(sub).map((b) => b.textContent)).toEqual(["낮음", "보통", "높음", "매우 높음", "최대"]);
    expect(checked(sub)).toEqual(["높음"]);
  });

  it("강도 없는 모델이면 추론 강도 줄 없음", () => {
    setup({ model: "m-c", effort: null });
    expect(screen.queryByRole("menuitem", { name: /^추론 강도/ })).toBeNull();
  });

  it("모델을 바꾸면 맞춘 강도와 함께 onPick 1회", async () => {
    const { user, onPick, onClose } = setup({ model: "m-a", effort: "xhigh" });
    await user.click(screen.getByRole("menuitemradio", { name: "Beta" }));
    expect(onClose).toHaveBeenCalledTimes(1);
    expect(onPick).toHaveBeenCalledExactlyOnceWith({ model: "m-b", effort: "medium" });
    await user.click(screen.getByRole("menuitemradio", { name: "Gamma" }));
    expect(onPick).toHaveBeenLastCalledWith({ model: "m-c", effort: null });
  });
});
