import type { presets } from "../../ipc";
import { Icon } from "../../ui/Icon";
import { format } from "../../ui/messages";
import styles from "./PresetList.module.css";
import bar from "./PresetTabs.module.css";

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
  /** 요청·저장 중이면 항목 선택·추가를 막는다. */
  busy: boolean;
  /** "" = 새 프리셋 추가. */
  onSelect: (id: string) => void;
}

/** 목록 한 줄: 윗줄 이름, 아랫줄 해상도·방향. 구분점은 감춰 두어 글자는 L_PRESET_ROW(명세 F3 예시)와 같다. */
function Row({ p, selected, busy, onSelect }: { p: Summary } & Pick<Props, "selected" | "busy" | "onSelect">) {
  const orient = format(ORIENT_KEY[p.orientation]);
  const row = format("L_PRESET_ROW", { name: p.name, w: p.w, h: p.h, orient });
  const dot = <span className={styles.dot}> · </span>;
  return (
    <button
      type="button"
      className={styles.item}
      title={row}
      aria-label={row}
      aria-pressed={p.id === selected}
      disabled={busy}
      onClick={() => onSelect(p.id)}
    >
      <span className={styles.name}>{p.name}</span>
      {dot}
      <span className={styles.size}>
        {format("L_SIZE", { w: p.w, h: p.h })}
        {dot}
        <span>{orient}</span>
      </span>
    </button>
  );
}

/** #items 목록(이름·해상도·방향, F3)과 추가. */
export function PresetList({ title, items, selected, busy, onSelect }: Props) {
  return (
    <div className={styles.list}>
      <div className={bar.listHead}>
        <h1>{title}</h1>
        <button type="button" className={styles.btn} data-testid="add" disabled={busy} onClick={() => onSelect("")}>
          <Icon name="plus" />
          {format("L_PRESET_NEW")}
        </button>
      </div>
      <div className={styles.items} data-testid="items">
        {items?.length === 0 && (
          <div className={styles.empty}>
            <p>{format("I_PRESET_EMPTY")}</p>
            <p className={styles.hint}>{format("I_PRESET_EMPTY_HINT")}</p>
          </div>
        )}
        {items?.map((p) => (
          <Row key={p.id} p={p} selected={selected} busy={busy} onSelect={onSelect} />
        ))}
      </div>
    </div>
  );
}

/** 위 막대 왼쪽: 고른 프리셋의 저장된 이름·크기·방향(새 프리셋은 `새 프리셋`). 크기 칸은 선택이 없어도 두어 버튼을 오른쪽 끝으로 민다. */
export function PresetHeading({ current, isNew }: { current: Summary | undefined; isNew: boolean }) {
  const name = current?.name ?? (isNew ? format("L_PRESET_NEW") : null);
  return (
    <>
      {name !== null && (
        <h2 className={bar.name} title={name}>
          {name}
        </h2>
      )}
      <span className={bar.size}>
        {current && (
          <>
            <span>{format("L_SIZE", { w: current.w, h: current.h })}</span>
            <span>{format(ORIENT_KEY[current.orientation])}</span>
          </>
        )}
      </span>
    </>
  );
}

interface ActionsProps {
  /** 목록에서 고른 프리셋(새 프리셋·선택 없음이면 undefined → 복제·삭제 막음). */
  current: Summary | undefined;
  busy: boolean;
  confirming: boolean;
  onConfirm: (on: boolean) => void;
  onDuplicate: (id: string) => void;
  onRemove: (id: string) => void;
}

/** 위 막대의 삭제·복제. 삭제는 인라인 확인 뒤에만 부른다. */
export function PresetActions({ current, busy, confirming, onConfirm, onDuplicate, onRemove }: ActionsProps) {
  const danger = `${styles.btn} ${styles.danger}`;
  return current && confirming ? (
    <>
      <span className={styles.ask}>{format("I_PRESET_DEL_CONFIRM", { name: current.name })}</span>
      <button type="button" className={danger} data-testid="delYes" disabled={busy} onClick={() => onRemove(current.id)}>
        {format("L_PRESET_DEL")}
      </button>
      <button type="button" className={styles.btn} data-testid="delNo" onClick={() => onConfirm(false)}>
        {format("L_CANCEL")}
      </button>
    </>
  ) : (
    <>
      <button type="button" className={`${danger} ${styles.del}`} data-testid="del" disabled={!current || busy} onClick={() => onConfirm(true)}>
        {format("L_PRESET_DEL")}
      </button>
      <button type="button" className={styles.btn} data-testid="dup" disabled={!current || busy} onClick={() => current && onDuplicate(current.id)}>
        {format("L_PRESET_DUP")}
      </button>
    </>
  );
}
