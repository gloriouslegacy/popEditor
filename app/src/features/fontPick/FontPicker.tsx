import { useEffect, useId, useLayoutEffect, useRef, useState, type FocusEvent, type KeyboardEvent, type RefObject } from "react";
import type { FontRef } from "../../domain";
import type { fonts } from "../../ipc";
import { Icon } from "../../ui/Icon";
import { format } from "../../ui/messages";
import { MyFonts } from "./MyFonts";
import { popPlace } from "./popPlace";
import { usePcFonts } from "./usePcFonts";
import styles from "./FontPicker.module.css";

/** 고른 값. `pcId` 가 있으면 아직 복사하지 않은 PC 폰트 — 실제로 쓰는 순간 부른 쪽이 복사한다(F20). */
export type FontPick = FontRef & { pcId?: string };

/** `weights` 는 내장·내 폰트 줄만(내 폰트 굵기별 삭제). */
export type Row = { key: string; name: string; text: string; hangul: boolean; current: boolean; pick: FontPick; weights?: number[] };

/** 내장·내 폰트 줄. 굵기는 지금 값이 있으면 유지, 없으면 그 패밀리의 첫 굵기. */
const familyRows = (families: fonts.FontFamily[] | null, source: fonts.FontFamily["source"], value: FontRef): Row[] =>
  (families ?? [])
    .filter((f) => f.source === source)
    .map((f) => ({
      key: f.family,
      name: f.family,
      text: f.family,
      hangul: false,
      current: f.family === value.family,
      pick: { family: f.family, weight: f.weights.includes(value.weight) ? value.weight : f.weights[0] },
      weights: f.weights,
    }));

/** PC 줄은 face 하나 = 한 줄이라 굵기를 함께 보인다. 순서는 백엔드가 준 그대로. */
const pcRows = (list: fonts.PcFont[], value: FontRef): Row[] =>
  list.map((p) => ({
    key: p.id,
    name: p.family,
    text: format("L_FONT_ROW", { name: p.family, weights: String(p.weight) }),
    hangul: p.hangul,
    current: p.family === value.family && p.weight === value.weight,
    pick: { family: p.family, weight: p.weight, pcId: p.id },
  }));

interface GroupProps {
  title: string;
  rows: Row[];
  onPick: (pick: FontPick) => void;
  /** PC 묶음만: 제목 옆 새로 고침·제목 아래 라이선스 줄. */
  pc?: { loading: boolean; reload: () => void };
}

function Group({ title, rows, onPick, pc }: GroupProps) {
  const id = useId();
  return (
    <div role="group" aria-labelledby={id} aria-busy={pc?.loading || undefined}>
      <h3 className={styles.head}>
        <span id={id}>{title}</span>
        {pc && (
          <button type="button" className={styles.refresh} aria-disabled={pc.loading} onClick={() => !pc.loading && pc.reload()}>
            <Icon name="sync" />
            {format("L_FONT_REFRESH")}
          </button>
        )}
      </h3>
      {pc && <p className={styles.note}>{format("I_FONT_LICENSE")}</p>}
      {rows.map((r) => (
        <button key={r.key} type="button" className={styles.opt} data-opt aria-current={r.current || undefined} onClick={() => onPick(r.pick)}>
          <span className={styles.name}>{r.text}</span>
          {r.hangul && <span className={styles.tag}>{format("L_FONT_TAG_HANGUL")}</span>}
          <span className={styles.check}>
            <Icon name="check" />
          </span>
        </button>
      ))}
    </div>
  );
}

/** ↑↓ 순환 대상: 팝업 안 포커스 가능한 것 전체(검색·줄·새로 고침·삭제·확인·폰트 파일 추가). 감춘 파일 칸은 뺀다. */
const FOCUSABLE = "input:not([hidden]), button:not(:disabled)";

interface PopupProps {
  id: string;
  anchor: RefObject<HTMLButtonElement | null>;
  value: FontRef;
  families: fonts.FontFamily[] | null;
  pc: ReturnType<typeof usePcFonts>;
  onPick: (pick: FontPick) => void;
  onClose: () => void;
  onFontsChanged: () => void;
}

/** 팝업: 검색·내장 → 내 폰트 → PC 폰트. 내장은 비면 숨기고 내 폰트는 비어도 보인다(추가 단추). */
function Popup({ id, anchor, value, families, pc, onPick, onClose, onFontsChanged }: PopupProps) {
  const [query, setQuery] = useState("");
  const searchId = useId();
  const pop = useRef<HTMLDivElement>(null);
  const search = useRef<HTMLInputElement>(null);
  // 자리를 잡은 뒤에 포커스한다 — 먼저 포커스하면 감싼 스크롤 칸이 팝업 쪽으로 밀린다.
  useLayoutEffect(() => {
    const place = () => {
      if (anchor.current && pop.current)
        Object.assign(pop.current.style, popPlace(anchor.current.getBoundingClientRect(), pop.current.offsetWidth, { width: innerWidth, height: innerHeight }));
    };
    place();
    search.current?.focus();
    addEventListener("resize", place);
    addEventListener("scroll", place, true);
    return () => {
      removeEventListener("resize", place);
      removeEventListener("scroll", place, true);
    };
  }, [anchor]);
  // 설정 창도 document 에서 Esc 를 받아 닫힌다 — 여기서 멈춰 팝업만 닫는다(useMenuButton 과 같은 까닭).
  const onKey = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.key === "Escape") {
      e.stopPropagation();
      return onClose();
    }
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    e.preventDefault();
    const list = [...e.currentTarget.querySelectorAll<HTMLElement>(FOCUSABLE)];
    const at = list.indexOf(document.activeElement as HTMLElement);
    list[(at + (e.key === "ArrowDown" ? 1 : list.length - 1)) % list.length]?.focus();
  };

  const q = query.trim().toLowerCase();
  const hit = (rows: Row[]) => rows.filter((r) => r.name.toLowerCase().includes(q));
  const builtin = hit(familyRows(families, "builtin", value));

  return (
    <div ref={pop} id={id} role="dialog" aria-label={format("L_FONT_PICK")} className={styles.pop} onKeyDown={onKey}>
      <div className={styles.query}>
        <label htmlFor={searchId}>{format("L_FONT_SEARCH")}</label>
        <input ref={search} id={searchId} type="search" className={styles.input} placeholder={format("L_FONT_SEARCH_HINT")} value={query} onChange={(e) => setQuery(e.target.value)} />
      </div>
      <div className={styles.list}>
        {builtin.length > 0 && <Group title={format("L_FONT_GROUP_BUILTIN")} rows={builtin} onPick={onPick} />}
        <MyFonts rows={hit(familyRows(families, "upload", value))} onPick={onPick} onChanged={onFontsChanged} />
        {pc.list && <Group title={format("L_FONT_GROUP_PC")} rows={hit(pcRows(pc.list, value))} onPick={onPick} pc={pc} />}
      </div>
    </div>
  );
}

interface Props {
  /** 접근성 이름. 보이는 라벨은 부른 쪽 칸에 있다. */
  label: string;
  /** `pcId` 가 있으면 아직 복사 전 PC 값 — 목록에 없어도 없음 표시를 하지 않는다. */
  value: FontPick;
  /** fonts.list 결과(내장·업로드), null = 읽는 중. */
  families: fonts.FontFamily[] | null;
  onChange: (pick: FontPick) => void;
  /** 내 폰트 업로드·삭제가 끝나면 부른다 — 부른 쪽이 fonts.list 를 다시 읽어 families 를 바꾼다. */
  onFontsChanged: () => void;
  disabled?: boolean;
}

/** 폰트 고르기 칸: 단추 + 팝업. 열 때마다 PC 목록을 다시 읽는다(F20). */
export function FontPicker({ label, value, families, onChange, onFontsChanged, disabled = false }: Props) {
  const [open, setOpen] = useState(false);
  const pc = usePcFonts();
  const wrap = useRef<HTMLDivElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const popId = useId();
  if (disabled && open) setOpen(false);
  // PC 목록은 열기 전엔 없다 — 내장·내 폰트 목록만으로 판정한다(복사 전 PC 값은 pcId 로 거름).
  const missing = families !== null && !value.pcId && !families.some((f) => f.family === value.family);

  // 확인 줄도 팝업 안(wrap)에 있어 확인하는 동안 바깥 누르기로 닫히지 않는다.
  useEffect(() => {
    if (!open) return;
    const onDoc = (e: MouseEvent) => {
      if (!wrap.current?.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("mousedown", onDoc);
    return () => document.removeEventListener("mousedown", onDoc);
  }, [open]);

  const toggle = () => {
    if (disabled) return;
    if (!open) pc.reload();
    setOpen(!open);
  };
  const close = () => {
    setOpen(false);
    trigger.current?.focus();
  };
  const pick = (p: FontPick) => {
    close();
    onChange(p);
  };
  // 내 폰트가 바뀌면 백엔드가 겹침을 다시 거른 PC 목록도 읽는다(F20).
  const fontsChanged = () => {
    onFontsChanged();
    pc.reload();
  };
  // Tab 으로 팝업 밖에 포커스가 가면 닫는다. 팝업 안 빈 곳 누르기(relatedTarget 없음)는 닫지 않는다.
  const onBlur = (e: FocusEvent<HTMLDivElement>) => {
    if (e.relatedTarget && !wrap.current?.contains(e.relatedTarget)) setOpen(false);
  };

  // 네이티브 disabled 는 잠그는 순간 단추의 포커스를 버린다 — aria-disabled 로 포커스를 남기고 열기만 막는다.
  return (
    <div ref={wrap} className={styles.wrap} onBlur={onBlur}>
      <button
        ref={trigger}
        type="button"
        className={styles.box}
        aria-label={label}
        aria-haspopup="dialog"
        aria-expanded={open}
        aria-controls={open ? popId : undefined}
        aria-disabled={disabled || undefined}
        onClick={toggle}
      >
        <span className={styles.name}>{missing ? format("L_FONT_MISSING", { name: value.family }) : value.family}</span>
        <Icon name="chevron-down" />
      </button>
      {open && <Popup id={popId} anchor={trigger} value={value} families={families} pc={pc} onPick={pick} onClose={close} onFontsChanged={fontsChanged} />}
    </div>
  );
}
