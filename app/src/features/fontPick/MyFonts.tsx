import { useEffect, useId, useRef, useState, type ChangeEvent, type KeyboardEvent } from "react";
import { asAppError, fonts, type AppError } from "../../ipc";
import { Icon } from "../../ui/Icon";
import { format, formatError } from "../../ui/messages";
import type { FontPick, Row } from "./FontPicker";
import styles from "./FontPicker.module.css";

type Target = { family: string; weight: number };
/** 열린 확인 줄. 문구는 키로 두고 그릴 때 format — 화면 언어가 바뀌어도 맞게. */
type Ask = Target & { text: string; yes: string; onYes: () => void };

interface Props {
  rows: Row[];
  onPick: (pick: FontPick) => void;
  /** 업로드·삭제가 끝나면 부른다 — 부른 쪽이 fonts.list 를 다시 읽는다. */
  onChanged: () => void;
}

/** `mark` 뒤 `locked` 가 풀리면 `target` 에 포커스 — 꺼진 단추에는 포커스가 가지 않아 예(업로드·삭제)는 끝난 뒤에 돌린다. */
function useRefocus(locked: boolean) {
  const target = useRef<HTMLButtonElement>(null);
  const pending = useRef(false);
  useEffect(() => {
    if (locked || !pending.current) return;
    pending.current = false;
    target.current?.focus();
  }, [locked]);
  const mark = () => {
    pending.current = true;
  };
  return { target, mark };
}

/**
 * `내 폰트` 묶음(F20): 줄마다 굵기별 삭제·묶음 끝 `폰트 파일 추가…`. 규칙은 F11 업로드 그대로 —
 * 같은 패밀리·굵기(conflict)면 덮어쓰기 확인 뒤 overwrite 로 다시 보내고, 삭제도 확인 뒤에만. 비어도 보인다.
 */
export function MyFonts({ rows, onPick, onChanged }: Props) {
  const id = useId();
  const file = useRef<HTMLInputElement>(null);
  const [ask, setAsk] = useState<Ask | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<AppError | null>(null);

  const run = <T,>(cmd: string, p: () => Promise<T>, done: (r: T) => void) => {
    setAsk(null);
    setBusy(true);
    setError(null);
    p()
      .then(done)
      .catch((e: unknown) => setError(asAppError(e, cmd, "fontPick")))
      .finally(() => setBusy(false));
  };
  const send = (f: File, overwrite = false) =>
    run(
      "fonts_upload",
      () => fonts.upload(f, overwrite),
      (r) => (r.status === "conflict" ? setAsk({ family: r.family, weight: r.weight, text: "I_FONT_OVERWRITE", yes: "L_FONT_OVERWRITE", onYes: () => send(f, true) }) : onChanged()),
    );
  const del = (t: Target) =>
    setAsk({ ...t, text: "I_FONT_DEL_CONFIRM", yes: "L_REMOVE", onYes: () => run("fonts_delete", () => fonts.remove(t.family, t.weight), onChanged) });
  const onFile = (e: ChangeEvent<HTMLInputElement>) => {
    const f = e.target.files?.[0];
    e.target.value = "";
    if (f) send(f);
  };
  const locked = busy || ask !== null;

  const { target: add, mark } = useRefocus(locked);
  const closeAsk = (then = () => setAsk(null)) => {
    mark();
    then();
  };
  // 팝업의 Esc(팝업 닫기)까지 가지 않게 여기서 멈춘다.
  const onKey = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.key !== "Escape" || !ask) return;
    e.stopPropagation();
    closeAsk();
  };

  return (
    <div role="group" aria-labelledby={id} aria-busy={busy || undefined} onKeyDown={onKey}>
      <h3 className={styles.head}>
        <span id={id}>{format("L_FONT_GROUP_MINE")}</span>
      </h3>
      {rows.map((r) => (
        <div key={r.key} className={styles.mine}>
          <button type="button" className={styles.opt} data-opt aria-current={r.current || undefined} onClick={() => onPick(r.pick)}>
            <span className={styles.name}>{r.text}</span>
            <span className={styles.check}>
              <Icon name="check" />
            </span>
          </button>
          {r.weights?.map((w) => (
            <button key={w} type="button" className={styles.small} aria-label={format("L_REMOVE_ITEM", { name: `${r.name} ${w}` })} disabled={busy} onClick={() => del({ family: r.name, weight: w })}>
              {format("L_REMOVE_ITEM", { name: w })}
            </button>
          ))}
        </div>
      ))}
      {ask && (
        <div className={styles.ask}>
          <span>{format(ask.text, { family: ask.family, weight: ask.weight })}</span>
          <button type="button" className={styles.small} onClick={() => closeAsk(ask.onYes)}>
            {format(ask.yes)}
          </button>
          <button type="button" className={styles.small} onClick={() => closeAsk()}>
            {format("L_CANCEL")}
          </button>
        </div>
      )}
      <button ref={add} type="button" className={styles.add} disabled={locked} onClick={() => file.current?.click()}>
        <Icon name="plus" />
        {format("L_FONT_ADD_FILE")}
      </button>
      <input ref={file} type="file" accept=".ttf,.otf" hidden data-testid="fontFile" disabled={locked} onChange={onFile} />
      {error && (
        <p className={styles.err} role="alert">
          {formatError(error)}
        </p>
      )}
    </div>
  );
}
