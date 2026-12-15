import { useEffect, useRef, useState, type Dispatch, type RefObject, type SetStateAction } from "react";
import { limits as L } from "../../domain";
import { asAppError, assets, log, toAppError, type Imported } from "../../ipc";
import { Icon } from "../../ui/Icon";
import { formatCount } from "../../ui/format";
import { format, formatError, getLanguage } from "../../ui/messages";
import styles from "./Attachments.module.css";

/**
 * 첨부 목록 한 줄: 가져오기 결과 + 고른 파일 크기(클립보드 첨부는 백엔드가 크기를 주지 않아 null).
 * key null = PDF/.ai 첫 페이지를 못 그려 참고만(요청 키에 없음).
 */
export type Attachment = Imported & { size: number | null };

// 백엔드 assets 의 확장자 판별(ALLOWED)과 같다. 크기 상한은 ipc assets.import 가 검사한다.
const TYPE = /\.(png|jpe?g|svg|pdf|ai)$/i;
const REF = /\.(pdf|ai)$/i;
const ALLOWED = "png, jpg, svg, pdf, ai";
const ACCEPT = ".png,.jpg,.jpeg,.svg,.pdf,.ai";
const KB = 1024;

const sizeText = (n: number): string =>
  n >= KB * KB ? format("L_SIZE_MB", { n: (n / KB / KB).toFixed(1) }) : format("L_SIZE_KB", { n: formatCount(Math.max(1, Math.round(n / KB))) });

/** `코드: 문구`, hint param(카탈로그 키, 예 SVG 다시 저장 안내)이 있으면 덧붙인다. */
const errorText = (e: { code: string; params: Record<string, string> }): string => (e.params.hint ? `${formatError(e)} ${format(e.params.hint)}` : formatError(e));

/** 요청에 넣을 tmp 자산 키(참고만인 파일은 키가 없어 빠진다). */
export const attachmentKeys = (files: Attachment[]): string[] => files.flatMap((f) => (f.key ? [f.key] : []));

type Ask = { text: string; answer: (skip: boolean) => void };
type Props = {
  files: Attachment[];
  onChange: Dispatch<SetStateAction<Attachment[]>>;
  /** 가져오는 중·손상 확인 중이면 true(만들기 버튼을 막는다). */
  onBusy: (busy: boolean) => void;
};

/** tmp 첨부 비우기. 백엔드 오류는 백엔드가 남기고 AppError 가 아닌 값만 한 줄(D6-1). */
const clearTmp = () =>
  void assets.clearTmp().catch((e: unknown) => {
    if (toAppError(e, "assets_clear_tmp") !== e) log.error("generate assets_clear_tmp E_IPC");
  });

/** 화면을 떠나면(언마운트) tmp 첨부를 비운다. */
function useClearTmpOnLeave() {
  const alive = useRef(true);
  useEffect(() => {
    alive.current = true;
    return () => {
      alive.current = false;
      clearTmp();
    };
  }, []);
  return alive;
}

/** 가져오기가 끝나면(손상 확인 대화를 닫은 뒤 포함) 포커스를 '파일 추가'로. 다른 칸(프롬프트 등)으로 옮긴 포커스는 빼앗지 않는다. */
function useFocusAddWhenDone(busy: boolean) {
  const root = useRef<HTMLDivElement>(null);
  const addBtn = useRef<HTMLButtonElement>(null);
  const wasBusy = useRef(false);
  useEffect(() => {
    const at = document.activeElement;
    if (wasBusy.current && !busy && (at === document.body || root.current?.contains(at))) addBtn.current?.focus();
    wasBusy.current = busy;
  }, [busy]);
  return { root, addBtn };
}

/** 손상 확인 상태와, 답(true = 빼고 진행)을 기다리는 confirm. */
function useAsk() {
  const [ask, setAsk] = useState<Ask | null>(null);
  const confirm = (text: string) =>
    new Promise<boolean>((resolve) => {
      const answer = (skip: boolean) => {
        setAsk(null);
        resolve(skip);
      };
      setAsk({ text, answer });
    });
  return [ask, confirm] as const;
}

/** 고른 파일을 형식·개수로 먼저 거르고 한 개씩 차례로 가져온다(백엔드 변환 동시 1건). 손상이면 빼고 계속할지 묻는다. */
function useImport({ files, onChange, onBusy }: Props) {
  const [errors, setErrors] = useState<string[]>([]);
  const [current, setCurrent] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [ask, confirm] = useAsk();
  const alive = useClearTmpOnLeave();
  const working = (on: boolean) => {
    setBusy(on);
    onBusy(on);
  };

  const add = async (picked: File[]) => {
    const errs: string[] = [];
    const reject = (text: string) => {
      errs.push(text);
      setErrors([...errs]);
    };
    setErrors([]);
    working(true);
    let n = files.length;
    for (const file of picked) {
      if (!alive.current) return;
      if (!TYPE.test(file.name)) {
        reject(formatError({ code: "E_FILE_TYPE", params: { file: file.name, allowed: ALLOWED } }));
        continue;
      }
      if (n >= L.attachmentsMax) {
        reject(formatError({ code: "E_TOO_MANY", params: { field: format("L_FIELD_ATTACH"), n: L.attachmentsMax } }));
        break;
      }
      setCurrent(file.name);
      try {
        const got = await assets.import(file);
        // 기다리는 동안 화면을 떠났으면 떠날 때 비운 뒤 생긴 이 파일도 비운다.
        if (!alive.current) return clearTmp();
        n += 1;
        onChange((prev) => [...prev, { ...got, size: file.size }]);
      } catch (e) {
        const err = toAppError(e, "assets_import");
        if (err !== e) log.error("generate assets_import E_IPC");
        setCurrent(null);
        if (err.code !== "E_FILE_BROKEN") reject(errorText(err));
        else if (!(await confirm(errorText(err)))) break;
      }
    }
    setCurrent(null);
    working(false);
  };
  return { errors, setErrors, current, ask, busy, add, working, alive };
}

type PasteDeps = Pick<Props, "onChange"> & {
  count: number;
  setErrors: (errors: string[]) => void;
  working: (on: boolean) => void;
  alive: RefObject<boolean>;
};

/** 클립보드 첨부: 백엔드가 읽고 검사·저장한다. 그림 번호는 이 화면에서 기억(떠나면 1부터). 진행 중 다시 부르면 무시. */
function usePaste({ count, onChange, setErrors, working, alive }: PasteDeps) {
  const next = useRef(1);
  const running = useRef(false);
  return async () => {
    if (running.current) return;
    running.current = true;
    setErrors([]);
    working(true);
    try {
      const got = await assets.paste(Math.max(0, L.attachmentsMax - count), next.current, getLanguage());
      if (!alive.current) return clearTmp();
      next.current = got.nextIndex;
      onChange((prev) => [...prev, ...got.added.map((a) => ({ ...a, size: null }))]);
      setErrors([...got.errors.map(errorText), ...(got.empty ? [formatError({ code: "I_CLIPBOARD_EMPTY" })] : [])]);
    } catch (e) {
      setErrors([errorText(asAppError(e, "assets_paste", "generate"))]);
    } finally {
      running.current = false;
      working(false);
    }
  };
}

const NON_TEXT_INPUTS = new Set(["checkbox", "radio", "button", "submit", "reset", "file", "range", "color", "image"]);
const isTextField = (t: EventTarget | null) =>
  t instanceof HTMLTextAreaElement || (t instanceof HTMLInputElement && !NON_TEXT_INPUTS.has(t.type));

/**
 * 생성 입력 화면의 Ctrl+V(F5 포커스 규칙): 글자 입력칸 + 붙여넣을 글자가 있으면 기본 붙여넣기 그대로,
 * 아니면 기본 동작을 막고 붙여넣기 버튼을 누른다 — 버튼이 꺼져 있으면(가져오는 중·생성 중 잠금) 아무 일도 없다.
 */
function usePasteKey(btn: RefObject<HTMLButtonElement | null>) {
  useEffect(() => {
    const onPaste = (e: ClipboardEvent) => {
      const t = e.target;
      if (isTextField(t) && e.clipboardData?.getData("text/plain")) return;
      e.preventDefault();
      btn.current?.click();
    };
    window.addEventListener("paste", onPaste);
    return () => window.removeEventListener("paste", onPaste);
  }, [btn]);
}

/** 손상 파일 확인: 그 파일을 빼고 남은 파일을 계속 가져올지. */
const BrokenAsk = ({ ask }: { ask: Ask }) => (
  <div className={styles.ask} data-testid="brokenAsk">
    <p>
      {ask.text}
      <br />
      {format("I_ATTACH_SKIP")}
    </p>
    <div className={styles.askBar}>
      <button type="button" className={styles.btn} autoFocus onClick={() => ask.answer(true)}>
        {format("L_ATTACH_SKIP")}
      </button>
      <button type="button" className={styles.btn} onClick={() => ask.answer(false)}>
        {format("L_CANCEL")}
      </button>
    </div>
  </div>
);

const FileRow = ({ file, busy, onRemove }: { file: Attachment; busy: boolean; onRemove: () => void }) => (
  <li>
    <span className={styles.name} title={file.name}>
      {file.name}
    </span>
    {REF.test(file.name) && <small>{format("L_ATTACH_REF")}</small>}
    {file.size !== null && <small className={styles.size}>{sizeText(file.size)}</small>}
    <button type="button" className={styles.icon} aria-label={format("L_ATTACH_REMOVE", { name: file.name })} disabled={busy} onClick={onRemove}>
      <Icon name="close" />
    </button>
    {file.key === null && <small className={styles.note}>{format("I_ATTACH_REF_ONLY")}</small>}
  </li>
);

/** 첨부 파일(F5): 파일 추가·끌어 놓기 → 목록(이름·크기·빼기). 형식·크기·개수 거부는 그 파일만, 칸 아래에. */
export function Attachments(props: Props) {
  const { files, onChange } = props;
  const { errors, setErrors, current, ask, busy, add, working, alive } = useImport(props);
  const paste = usePaste({ count: files.length, onChange, setErrors, working, alive });
  const [over, setOver] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  const pasteBtn = useRef<HTMLButtonElement>(null);
  usePasteKey(pasteBtn);
  const { root, addBtn } = useFocusAddWhenDone(busy);
  const remove = (i: number) => {
    onChange((prev) => prev.filter((_, j) => j !== i));
    setErrors([]);
    addBtn.current?.focus();
  };

  return (
    <div
      ref={root}
      className={`${styles.field} ${over ? styles.over : ""}`}
      role="group"
      aria-labelledby="gen-attach-label"
      data-testid="attachments"
      onDragOver={(e) => {
        e.preventDefault();
        setOver(!busy);
      }}
      onDragLeave={() => setOver(false)}
      onDrop={(e) => {
        e.preventDefault();
        setOver(false);
        if (!busy) void add([...e.dataTransfer.files]);
      }}
    >
      <div className={styles.head}>
        <span className={styles.label} id="gen-attach-label">
          {format("L_FIELD_ATTACH")}
        </span>
        <button ref={addBtn} type="button" className={styles.btn} disabled={busy} onClick={() => input.current?.click()}>
          {format("L_ATTACH_ADD")}
        </button>
        <button ref={pasteBtn} type="button" className={styles.btn} disabled={busy} onClick={() => void paste()}>
          {format("L_ATTACH_PASTE")}
        </button>
        <input
          ref={input}
          type="file"
          multiple
          accept={ACCEPT}
          hidden
          data-testid="fileInput"
          onChange={(e) => {
            const picked = [...(e.target.files ?? [])];
            e.target.value = "";
            void add(picked);
          }}
        />
      </div>
      <small className={styles.hint}>
        {format("I_ATTACH_PHOTO")}
        <br />
        {format("I_ATTACH_REF")}
      </small>
      {files.length > 0 && (
        <ul className={styles.files}>
          {files.map((f, i) => (
            <FileRow key={`${f.key ?? f.name}-${i}`} file={f} busy={busy} onRemove={() => remove(i)} />
          ))}
        </ul>
      )}
      {/* 읽어 주는 영역은 늘 두고 내용만 넣는다(새로 그린 영역은 화면 읽기 프로그램이 놓친다). */}
      <p className={styles.hint} role="status">
        {current && format("I_ATTACH_LOADING", { file: current })}
      </p>
      <div role="alert">
        {ask && <BrokenAsk ask={ask} />}
        {errors.length > 0 && (
          <p className={styles.err} data-testid="fileErr">
            {errors.join("\n")}
          </p>
        )}
      </div>
    </div>
  );
}
