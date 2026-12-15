import { useId, type RefObject, type SyntheticEvent } from "react";
import type { skills } from "../../../ipc";
import { useSkills } from "../skills/skillsStore";
import { skillsOver } from "./pick";
import { skillComboProps } from "./SkillPopup";
import { useSkillTrigger } from "./useSkillTrigger";

type Args = {
  /** 고른 스킬 칩 이름(고른 순). 칩 수명(결과 때 비움)은 부르는 쪽이 가진다. */
  chips: string[];
  onChips: (update: (chips: string[]) => string[]) => void;
  /** 고르면 `/검색어` 를 뺀 글로 입력칸 값을 바꾼다. */
  onText: (text: string) => void;
  /** 칩 `×` 뒤 포커스를 돌릴 입력칸. */
  inputRef: RefObject<HTMLTextAreaElement | null>;
};

/**
 * 입력칸 하나의 스킬 칩 배선(F15): 맨 앞 `/`·`$` 팝업, 칩 더하기·빼기(뺀 뒤 입력칸 포커스), 콤보박스 속성(blur 때 닫음).
 * 목록 id 는 입력칸마다 useId(생성·수정 입력칸이 겹치지 않게). error = 보낼 수 없는 칩·합계 초과(보내기를 막는다).
 * 입력칸 onChange 에서는 부르는 쪽이 `trigger.scan` 을 부른다.
 */
export function useSkillField(place: skills.SkillWhere, { chips, onChips, onText, inputRef }: Args) {
  const listId = useId();
  const { rows } = useSkills();
  const trigger = useSkillTrigger(place, chips, (name, rest) => {
    onChips((c) => [...c, name]);
    onText(rest);
  });
  const remove = (name: string) => {
    onChips((c) => c.filter((n) => n !== name));
    inputRef.current?.focus();
  };
  const comboProps = {
    ...skillComboProps(trigger, listId),
    onSelect: (e: SyntheticEvent<HTMLTextAreaElement>) => trigger.scan(e.currentTarget),
    onKeyDown: trigger.onKeyDown,
    onBlur: trigger.close,
  };
  return { trigger, listId, comboProps, remove, error: skillsOver(rows ?? [], place, chips) };
}
