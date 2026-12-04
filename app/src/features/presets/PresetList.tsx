import { useState } from "react";
import type { presets } from "../../ipc";
import { format } from "../../ui/messages";
import styles from "./PresetList.module.css";

type Summary = presets.PresetSummary;

const ORIENT_KEY = {
  landscape: "L_ORIENT_LANDSCAPE",
  portrait: "L_ORIENT_PORTRAIT",
  square: "L_ORIENT_SQUARE",
} as const;

interface Props {
  title: string;
  /** null = 아직 못 읽음(빈 목록 안내를 띄우지 않는다). */
  items: Summary[] | null;
  /** null = 선택 없음, "" = 새 프리셋 편집. */
  selected: string | null;
  /** 요청·저장 중이면 항목 선택·추가·복제·삭제(확인 포함)를 막는다. */
  busy: boolean;
  onSelect: (id: string) => void;
  onAdd: () => void;
  onDuplicate: (id: string) => void;
  onRemove: (id: string) => void;
}

/** #items 목록(이름·해상도·방향, F3)과 추가·복제·삭제. 삭제는 인라인 확인 뒤에만 부른다. */
export function PresetList({ title, items, selected, busy, onSelect, onAdd, onDuplicate, onRemove }: Props) {
  const [confirming, setConfirming] = useState(false);
  const current = items?.find((p) => p.id === selected);

  const select = (id: string) => {
    setConfirming(false);
    onSelect(id);
  };

  return (
    <div className={styles.list}>
      <div className={styles.head}>
        <h1 className={styles.title}>{title}</h1>
        <button type="button" className={styles.btn} data-testid="add" disabled={busy} onClick={onAdd}>
          {format("L_PRESET_ADD")}
        </button>
      </div>
      <div data-testid="items">
        {items?.length === 0 && <p className={styles.note}>{format("I_PRESET_EMPTY")}</p>}
        {items?.map((p) => (
          <button
            type="button"
            key={p.id}
            className={`${styles.item} ${p.id === selected ? styles.sel : ""}`}
            aria-pressed={p.id === selected}
            disabled={busy}
            onClick={() => select(p.id)}
          >
            {format("L_PRESET_ROW", { name: p.name, w: p.w, h: p.h, orient: format(ORIENT_KEY[p.orientation]) })}
          </button>
        ))}
      </div>
      {current && confirming ? (
        <div className={styles.foot}>
          <span>{format("I_PRESET_DEL_CONFIRM", { name: current.name })}</span>
          <button type="button" className={`${styles.btn} ${styles.danger}`} data-testid="delYes" disabled={busy} onClick={() => onRemove(current.id)}>
            {format("L_PRESET_DEL")}
          </button>
          <button type="button" className={styles.btn} data-testid="delNo" onClick={() => setConfirming(false)}>
            {format("L_CANCEL")}
          </button>
        </div>
      ) : (
        <div className={styles.foot}>
          <button type="button" className={styles.btn} data-testid="dup" disabled={!current || busy} onClick={() => current && onDuplicate(current.id)}>
            {format("L_PRESET_DUP")}
          </button>
          <button type="button" className={`${styles.btn} ${styles.danger}`} data-testid="del" disabled={!current || busy} onClick={() => setConfirming(true)}>
            {format("L_PRESET_DEL")}
          </button>
        </div>
      )}
    </div>
  );
}
