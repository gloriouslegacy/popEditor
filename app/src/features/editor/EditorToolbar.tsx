import { useId, useState } from "react";
import type { Canvas, Element, ProjectMeta } from "../../domain";
import type { fonts } from "../../ipc";
import { Icon, type IconName } from "../../ui/Icon";
import { format, formatError } from "../../ui/messages";
import { FontPicker } from "../fontPick";
import { AlignButtons } from "./AlignButtons";
import { checkField, type FieldError, type FieldValue } from "./fieldRules";
import { useFontApply, type FontLock } from "./FontFields";
import type { Dialog } from "./useEditorDialogs";
import styles from "./Editor.module.css";

export type TextElement = Extract<Element, { kind: "text" }>;

const REGULAR = 400;
const BOLD = 700;

type QuickProps = {
  el: TextElement;
  /** fonts.list 결과, null = 읽는 중. */
  families: fonts.FontFamily[] | null;
  /** 검사를 통과한 값만(속성 패널 onChange 와 같음). */
  onProp: (value: FieldValue) => void;
  onFontsChanged: () => Promise<void>;
  /** PC 폰트 복사 잠금 — 속성 패널과 같은 것. */
  fontLock: FontLock;
};

/**
 * 빠른 서식(F21 A안, T21.13): 폰트·글자 크기·굵게·정렬(F24). 검사·PC 폰트 복사는 속성 패널과 같은 함수(checkField·useFontApply).
 * 크기는 떠날 때·Enter 에 검사하고 거부면 지금 값으로 돌린다. `굵게` 는 그 패밀리에 400 과 700 이 둘 다 있을 때만 켤 수 있다
 * (하나만 있으면 끄거나 켠 쪽이 "(없음)" 이 된다, 메인 결정 2026-12-17).
 */
function QuickFormat({ el, families, onProp, onFontsChanged, fontLock }: QuickProps) {
  const errId = useId();
  const font = useFontApply((value) => onProp({ field: "font", value }), onFontsChanged, fontLock);
  const [sizeErr, setSizeErr] = useState<FieldError | null>(null);
  const size = String(el.size);
  const [draft, setDraft] = useState(size);
  const [prev, setPrev] = useState(size);
  // 속성 패널에서 크기를 고쳐도 여기 남은 오류는 옛 입력 것이라 지운다.
  if (prev !== size) {
    setPrev(size);
    setDraft(size);
    setSizeErr(null);
  }
  const commit = () => {
    const r = checkField(el, "size", draft);
    setSizeErr(r.ok ? null : r.error);
    if (!r.ok) setDraft(size);
    else if (draft !== size) onProp(r.value);
  };
  const bold = el.font.weight >= BOLD;
  const weights = families?.find((f) => f.family === el.font.family)?.weights ?? [];
  const missing = [REGULAR, BOLD].find((w) => !weights.includes(w));
  return (
    <div className={styles.quick}>
      <div className={styles.quickFont}>
        <FontPicker label={format("L_FIELD_FONT")} value={el.font} families={families} onChange={font.pick} onFontsChanged={onFontsChanged} disabled={font.copying} />
      </div>
      <input
        className={`${styles.input} ${styles.quickSize}`}
        inputMode="numeric"
        aria-label={format("L_FIELD_SIZE")}
        title={format("L_FIELD_SIZE")}
        value={draft}
        disabled={font.copying}
        aria-invalid={Boolean(sizeErr)}
        aria-describedby={sizeErr ? errId : undefined}
        onChange={(e) => setDraft(e.target.value)}
        onBlur={commit}
        onKeyDown={(e) => e.key === "Enter" && commit()}
      />
      <button
        type="button"
        className={`${styles.btn} ${styles.ghost} ${styles.icon}`}
        aria-label={format("L_EDITOR_BOLD")}
        title={missing === undefined ? format("L_EDITOR_BOLD") : format("L_FONT_MISSING", { name: `${el.font.family} ${missing}` })}
        aria-pressed={bold}
        disabled={missing !== undefined || font.copying}
        onClick={() => onProp({ field: "font", value: { ...el.font, weight: bold ? REGULAR : BOLD } })}
      >
        <Icon name="bold" />
      </button>
      <AlignButtons value={el.align} disabled={font.copying} onAlign={(value) => onProp({ field: "align", value })} />
      <div className={styles.quickErr}>
        {sizeErr && (
          <p id={errId} role="alert">
            {formatError({ code: sizeErr.code, params: { ...sizeErr.params, field: format("L_FIELD_SIZE") } })}
          </p>
        )}
        {font.error && <p role="alert">{font.error}</p>}
      </div>
    </div>
  );
}

type Props = {
  meta: ProjectMeta;
  canvas: Canvas;
  canUndo: boolean;
  busy: boolean;
  /** 프리셋이 사라졌는지(null 은 아직 모름 — 재적용 끔). */
  gone: boolean | null;
  hintId: string;
  leaving: boolean;
  open: (id: NonNullable<Dialog>) => void;
  onExport: () => void;
  /** 오른쪽 `편집` 패널이 보이는지와 그 패널 id(화면 메모리만, 저장 안 함). */
  side: boolean;
  sideId: string;
  onSide: () => void;
  /** 고른 글자 요소(그 밖·선택 없음이면 null — 빠른 서식 자리를 숨김). */
  text: TextElement | null;
} & Omit<QuickProps, "el">;

/** 편집 화면 도구 줄(F21 A안): 이름·프리셋, 다시 적용·되돌리기 아이콘, 빠른 서식, 편집 패널 토글·템플릿 저장, 끝에 주 버튼 출력. */
export function EditorToolbar(p: Props) {
  const { meta, canvas, busy, gone } = p;
  const iconButton = (id: NonNullable<Dialog>, testId: string, icon: IconName, label: string, title: string, disabled: boolean, describedBy?: string) => (
    <button
      type="button"
      className={`${styles.btn} ${styles.ghost} ${styles.icon}`}
      onClick={() => p.open(id)}
      disabled={disabled}
      aria-label={format(label)}
      title={format(title)}
      aria-describedby={describedBy}
      data-testid={testId}
    >
      <Icon name={icon} />
    </button>
  );
  return (
    <div className={styles.bar}>
      <h1>{meta.name}</h1>
      <small>{format("L_EDITOR_PRESET", { name: meta.preset.name, w: canvas.w, h: canvas.h })}</small>
      {iconButton("reapply", "reapplyPreset", "sync", "L_EDITOR_REAPPLY", "L_EDITOR_REAPPLY", gone !== false || busy, gone ? p.hintId : undefined)}
      <span className={styles.sep} />
      {iconButton("undo", "undo", "undo", "L_EDIT_UNDO", "L_EDIT_UNDO_TITLE", !p.canUndo || busy)}
      {p.text && (
        <>
          <span className={styles.sep} />
          <QuickFormat key={p.text.id} el={p.text} families={p.families} onProp={p.onProp} onFontsChanged={p.onFontsChanged} fontLock={p.fontLock} />
        </>
      )}
      <span className={styles.grow} />
      <button
        type="button"
        className={`${styles.btn} ${styles.ghost}`}
        onClick={p.onSide}
        aria-pressed={p.side}
        aria-controls={p.sideId}
        title={format("L_EDITOR_SIDE_TITLE")}
        data-testid="sideToggle"
      >
        <Icon name="panel" />
        {format("L_EDITOR_SIDE")}
      </button>
      <button type="button" className={styles.btn} onClick={() => p.open("template")} data-testid="saveTpl">
        {format("L_EDITOR_SAVE_TEMPLATE")}
      </button>
      <button type="button" className={styles.primary} onClick={p.onExport} disabled={busy || p.leaving} data-testid="toExport">
        {format("L_SCREEN_EXPORT")}
      </button>
    </div>
  );
}
