import { useEffect, useId, useRef, useState, type ChangeEvent, type FormEvent, type KeyboardEvent } from "react";
import { Icon } from "../../../ui/Icon";
import { Modal } from "../../../ui/Modal";
import { format } from "../../../ui/messages";
import type { ImportFlow, ImportWindow } from "./importFlow";
import styles from "./Skills.module.css";
import { errorText, modalKeys, SameName } from "./skillsUi";

type Item = [key: string, run: () => void];

/** 스킬 절 `추가`: 네 경로 메뉴 · 붙여넣기·링크 창 · 같은 이름 확인. 상태와 요청은 `useImportFlow`(절이 가짐). */
export function ImportMenu({ flow }: { flow: ImportFlow }) {
  const items: Item[] = [
    ["L_SKILL_ADD_FOLDER", () => void flow.folder()],
    ["L_SKILL_ADD_ZIP", () => void flow.zip()],
    ["L_SKILL_ADD_PASTE", () => flow.openWindow("paste")],
    ["L_SKILL_ADD_LINK", () => flow.openWindow("link")],
  ];
  return (
    <>
      <AddMenu items={items} busy={flow.busy} />
      {flow.open && <TextWindow key={flow.open} kind={flow.open} flow={flow} />}
      {flow.asked && <SameName name={flow.asked.name} onYes={() => void flow.overwrite()} onNo={flow.cancelAsk} />}
    </>
  );
}

/** `추가` 메뉴: 열면 첫 항목으로, ↑↓ 로 돌고, Esc·고르기는 닫고 단추로, Tab·바깥 누르기는 닫기만. 진행 중에는 열리지 않는다. */
function AddMenu({ items, busy }: { items: Item[]; busy: boolean }) {
  const [open, setOpen] = useState(false);
  const wrap = useRef<HTMLDivElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const menuId = useId();
  const entries = () => [...(wrap.current?.querySelectorAll<HTMLElement>('[role="menuitem"]') ?? [])];

  useEffect(() => {
    if (!open) return;
    entries()[0]?.focus();
    const onDoc = (e: MouseEvent) => {
      if (!wrap.current?.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("mousedown", onDoc);
    return () => document.removeEventListener("mousedown", onDoc);
  }, [open]);

  const close = () => {
    setOpen(false);
    trigger.current?.focus();
  };
  // 설정 창도 document 에서 Esc 를 받아 닫힌다. React 는 루트에서 먼저 받으므로 여기서 멈춰 메뉴만 닫는다.
  const onKey = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.key === "Escape") e.stopPropagation();
    if (e.key === "Escape" || e.key === "Tab") return close();
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    e.preventDefault();
    const list = entries();
    const at = list.indexOf(document.activeElement as HTMLElement);
    list[(at + (e.key === "ArrowDown" ? 1 : list.length - 1)) % list.length]?.focus();
  };

  return (
    <div ref={wrap} className={styles.more} onKeyDown={open ? onKey : undefined}>
      <button
        ref={trigger}
        type="button"
        className={`${styles.btn} ${styles.pri}`}
        // shortcut: .btn 에 gap 이 없어 여기서 줌, Skills.module.css .btn 에 gap 이 생기면 지움.
        style={{ gap: "var(--space-2)" }}
        aria-haspopup="menu"
        aria-expanded={open}
        aria-controls={open ? menuId : undefined}
        aria-disabled={busy}
        onClick={() => !busy && setOpen(!open)}
      >
        {format(busy ? "L_SKILL_IMPORTING" : "L_SKILL_ADD")}
        <Icon name="chevron-down" />
      </button>
      {open && (
        <ul id={menuId} role="menu" aria-label={format("L_SKILL_ADD")} className={styles.menu}>
          {items.map(([key, run]) => (
            <li key={key} role="none">
              <button
                type="button"
                role="menuitem"
                onClick={() => {
                  close();
                  run();
                }}
              >
                {format(key)}
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

const TEXT = {
  paste: { title: "L_SKILL_ADD_PASTE", label: "L_SKILL_PASTE_LABEL", hints: ["L_SKILL_PASTE_HINT"] },
  link: { title: "L_SKILL_ADD_LINK", label: "L_SKILL_LINK_LABEL", hints: ["L_SKILL_LINK_HINT", "L_SKILL_LINK_HINT_FILE"] },
};

/** 붙여넣기(여러 줄)·링크(한 줄) 창. 실패하면 넣은 글을 두고 오류를 칸 아래에, 진행 중에는 단추·Esc 를 막는다. */
function TextWindow({ kind, flow }: { kind: ImportWindow; flow: ImportFlow }) {
  const [value, setValue] = useState("");
  const id = useId();
  const t = TEXT[kind];
  const { busy, error } = flow;
  // Modal 은 첫 input·button 으로 포커스를 보내 textarea 를 건너뛴다. 이 효과는 Modal 의 것 뒤에 돈다.
  useEffect(() => document.getElementById(id)?.focus(), [id]);

  const submit = (e: FormEvent) => {
    e.preventDefault();
    void (kind === "paste" ? flow.paste(value) : flow.link(value));
  };
  const props = {
    id,
    value,
    spellCheck: false,
    "aria-invalid": error !== null,
    "aria-describedby": error ? `${id}-hint ${id}-err` : `${id}-hint`,
    onChange: (e: ChangeEvent<HTMLInputElement | HTMLTextAreaElement>) => setValue(e.target.value),
  };
  return (
    <div className={styles.wide} onKeyDown={modalKeys(flow.closeWindow)}>
      <Modal title={format(t.title)} onClose={flow.closeWindow} testId={`skillImport_${kind}`}>
        <form className={styles.form} noValidate onSubmit={submit}>
          <div className={styles.fld}>
            <label htmlFor={id}>{format(t.label)}</label>
            {kind === "paste" ? <textarea {...props} /> : <input {...props} type="url" autoComplete="off" />}
            <small id={`${id}-hint`}>
              {t.hints.map((k, i) => (
                <span key={k}>
                  {i > 0 && <br />}
                  {format(k)}
                </span>
              ))}
            </small>
            {error && (
              <p id={`${id}-err`} className={styles.err}>
                {errorText(error)}
              </p>
            )}
          </div>
          <div className={styles.actions}>
            <button type="button" className={styles.btn} aria-disabled={busy} onClick={flow.closeWindow}>
              {format("L_CANCEL")}
            </button>
            <button type="submit" className={`${styles.btn} ${styles.pri}`} aria-disabled={busy}>
              {format(busy ? "L_SKILL_IMPORTING" : "L_SKILL_IMPORT")}
            </button>
          </div>
        </form>
      </Modal>
    </div>
  );
}
