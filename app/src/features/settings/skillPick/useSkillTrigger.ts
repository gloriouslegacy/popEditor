import { useEffect, useLayoutEffect, useMemo, useRef, useState, type KeyboardEvent } from "react";
import type { skills } from "../../../ipc";
import { load, useSkills } from "../skills/skillsStore";
import { candidates } from "./pick";

/** 커서 앞 글 전체가 `/검색어`·`$검색어` 일 때만(입력칸 맨 앞, F15). 검색어에 공백이 들어오면 닫힌다. */
const TRIGGER = /^[/$](\S*)$/;

type Open = { query: string; cut: number };

export type SkillTrigger = {
  /** 열린 팝업의 후보. 비었으면 팝업은 닫혀 있다. */
  hits: skills.SkillRow[];
  active: number;
  /** 입력칸 onChange·onSelect 에서 그 입력칸으로 부른다. */
  scan: (field: HTMLTextAreaElement) => void;
  /** 팝업이 열렸을 때만 ↑↓·Enter·Esc 를 처리하고 preventDefault, IME 조합 중에는 손대지 않는다. */
  onKeyDown: (e: KeyboardEvent<HTMLTextAreaElement>) => void;
  pick: (index: number) => void;
  close: () => void;
};

/**
 * 입력칸의 `/`·`$` 스킬 부르기(F15). 후보가 0개면 닫히고 친 글자는 그대로 둔다.
 * 고르면 `onPick(이름, 남은 글)` — 친 `/검색어` 를 뺀 글을 부르는 쪽이 입력칸 값으로 넣는다.
 */
export function useSkillTrigger(
  place: skills.SkillWhere,
  chips: readonly string[],
  onPick: (name: string, rest: string) => void,
): SkillTrigger {
  const { rows } = useSkills();
  const [open, setOpen] = useState<Open | null>(null);
  const [active, setActive] = useState(0);
  const field = useRef<HTMLTextAreaElement | null>(null);
  const caretHome = useRef(false);
  const hits = useMemo(
    () => (open ? candidates(rows ?? [], place, chips, open.query) : []),
    [open, rows, place, chips],
  );
  const current = Math.min(active, Math.max(hits.length - 1, 0));

  useEffect(() => void load(), []);
  useLayoutEffect(() => {
    if (!caretHome.current || !field.current) return;
    caretHome.current = false;
    field.current.focus();
    field.current.setSelectionRange(0, 0);
  });

  const close = (): void => setOpen(null);
  const scan = (el: HTMLTextAreaElement): void => {
    field.current = el;
    const m = TRIGGER.exec(el.value.slice(0, el.selectionStart));
    setOpen(m ? { query: m[1], cut: m[0].length } : null);
    setActive(0);
  };
  const pick = (index: number): void => {
    const skill = hits[index];
    if (!skill || !open || !field.current) return;
    caretHome.current = true;
    onPick(skill.name, field.current.value.slice(open.cut));
    close();
  };
  const onKeyDown = (e: KeyboardEvent<HTMLTextAreaElement>): void => {
    if (!hits.length || e.nativeEvent.isComposing) return;
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      setActive((current + (e.key === "ArrowDown" ? 1 : hits.length - 1)) % hits.length);
    } else if (e.key === "Enter") pick(current);
    else if (e.key === "Escape") close();
    else return;
    e.preventDefault();
  };
  return { hits, active: current, scan, onKeyDown, pick, close };
}
