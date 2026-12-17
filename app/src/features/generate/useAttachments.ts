import { useEffect, useRef, useState, type Dispatch, type RefObject, type SetStateAction } from "react";
import { limits as L } from "../../domain";
import { asAppError, assets, log, toAppError, type Imported } from "../../ipc";
import { format, formatError, getLanguage } from "../../ui/messages";
import { useMenuButton } from "../../ui/useMenuButton";
import { getResultList } from "./resultStore";

/**
 * 첨부 목록 한 줄: 가져오기 결과 + 고른 파일 크기(클립보드 첨부는 백엔드가 크기를 주지 않아 null).
 * key null = PDF/.ai 첫 페이지를 못 그려 참고만(요청 키에 없음).
 */
export type Attachment = Imported & { size: number | null };

// 백엔드 assets 의 확장자 판별(ALLOWED)과 같다. 크기 상한은 ipc assets.import 가 검사한다.
const TYPE = /\.(png|jpe?g|svg|pdf|ai)$/i;
const ALLOWED = "png, jpg, svg, pdf, ai";

/** `코드: 문구`, hint param(카탈로그 키, 예 SVG 다시 저장 안내)이 있으면 덧붙인다. */
const errorText = (e: { code: string; params: Record<string, string> }): string => (e.params.hint ? `${formatError(e)} ${format(e.params.hint)}` : formatError(e));

/** 요청에 넣을 tmp 자산 키(참고만인 파일은 키가 없어 빠진다). */
export const attachmentKeys = (files: Attachment[]): string[] => files.flatMap((f) => (f.key ? [f.key] : []));

export type Ask = { text: string; answer: (skip: boolean) => void };
export type AttachmentsProps = {
  files: Attachment[];
  onChange: Dispatch<SetStateAction<Attachment[]>>;
  /** 생성 중 잠금: `+` 메뉴·Ctrl+V·끌어 놓기를 받지 않는다. */
  locked: boolean;
};

/**
 * tmp 첨부 중 시안 목록이 쓰는 키만 남기고 비운다(F19 — 프로젝트를 만들 때 복사하므로). 입력칸 첨부는 화면을 떠나면 버려져 남기지 않는다.
 * 백엔드 오류는 백엔드가 남기고 AppError 가 아닌 값만 한 줄(D6-1).
 */
const clearTmp = () =>
  void assets.retainTmp(getResultList()?.attachments ?? []).catch((e: unknown) => asAppError(e, "assets_retain_tmp", "generate"));

/** 화면을 떠나면(언마운트) tmp 첨부를 비운다(목록이 쓰는 것은 남김). */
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

/** 가져오기가 끝나면(손상 확인 대화를 닫은 뒤 포함) 포커스를 `+` 로. 다른 칸(프롬프트 등)으로 옮긴 포커스는 빼앗지 않는다. */
function useFocusAddWhenDone(busy: boolean, addBtn: RefObject<HTMLButtonElement | null>) {
  const root = useRef<HTMLDivElement>(null);
  const wasBusy = useRef(false);
  useEffect(() => {
    const at = document.activeElement;
    if (wasBusy.current && !busy && (at === document.body || root.current?.contains(at))) addBtn.current?.focus();
    wasBusy.current = busy;
  }, [busy, addBtn]);
  return root;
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
function useImport({ files, onChange }: AttachmentsProps) {
  const [errors, setErrors] = useState<string[]>([]);
  const [current, setCurrent] = useState<string | null>(null);
  const [busy, working] = useState(false);
  const [ask, confirm] = useAsk();
  const alive = useClearTmpOnLeave();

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

type PasteDeps = Pick<AttachmentsProps, "onChange"> & {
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
 * 아니면 기본 동작을 막고 `run`(붙여넣기 메뉴 항목과 같은 경로)을 부른다.
 */
function usePasteKey(run: () => void) {
  const latest = useRef(run);
  useEffect(() => {
    latest.current = run;
  });
  useEffect(() => {
    const onPaste = (e: ClipboardEvent) => {
      const t = e.target;
      if (isTextField(t) && e.clipboardData?.getData("text/plain")) return;
      e.preventDefault();
      latest.current();
    };
    window.addEventListener("paste", onPaste);
    return () => window.removeEventListener("paste", onPaste);
  }, []);
}

/**
 * 첨부 규칙(F5·F19): 가져오기·붙여넣기·빼기·떠날 때 tmp 정리·포커스 복귀와 `+` 메뉴 상태.
 * 가져오는 중이거나 잠금이면 메뉴·Ctrl+V·끌어 놓기가 아무 일도 하지 않는다. `root` 는 목록·안내 묶음.
 */
export function useAttachments(props: AttachmentsProps) {
  const { files, onChange, locked } = props;
  const { errors, setErrors, current, ask, busy, add, working, alive } = useImport(props);
  const runPaste = usePaste({ count: files.length, onChange, setErrors, working, alive });
  const off = busy || locked;
  const menu = useMenuButton(off);
  const root = useFocusAddWhenDone(busy, menu.buttonProps.ref);
  const paste = () => {
    if (!off) void runPaste();
  };
  usePasteKey(paste);
  const remove = (i: number) => {
    onChange((prev) => prev.filter((_, j) => j !== i));
    setErrors([]);
    menu.buttonProps.ref.current?.focus();
  };
  const addFiles = (picked: File[]) => {
    if (!off) void add(picked);
  };
  return { errors, loading: current, ask, busy, off, add: addFiles, paste, remove, root, menu };
}
