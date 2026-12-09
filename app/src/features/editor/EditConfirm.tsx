import { useState } from "react";
import type { Design } from "../../domain";
import { AppError, log, projects } from "../../ipc";
import { format, formatError } from "../../ui/messages";
import { Modal } from "../../ui/Modal";
import type { Autosave } from "./useAutosave";
import { toError } from "./useProject";
import styles from "./Editor.module.css";

type ConfirmProps = {
  title: string;
  text: string;
  yes: string;
  no: string;
  onYes: () => void;
  /** 아니오·Esc. */
  onNo: () => void;
  /** 진행 중이면 두 버튼·Esc 를 막는다. */
  busy?: boolean;
  /** 버튼 근처에 보일 실패 문구. */
  error?: string | null;
  testId: string;
};

/** 예/아니오 확인창(F7 덮어쓰기·되돌리기 공용, ui/Modal). */
export function EditConfirm({ title, text, yes, no, onYes, onNo, busy = false, error = null, testId }: ConfirmProps) {
  return (
    <Modal title={title} onClose={busy ? () => undefined : onNo} testId={testId}>
      <p className={styles.body}>{text}</p>
      {error && (
        <p className={styles.err} role="alert">
          {error}
        </p>
      )}
      <div className={styles.row}>
        <button type="button" className={styles.btn} onClick={onNo} disabled={busy}>
          {no}
        </button>
        <button type="button" className={styles.primary} onClick={onYes} disabled={busy}>
          {yes}
        </button>
      </div>
    </Modal>
  );
}

type UndoProps = {
  id: string;
  name: string;
  /** 직렬화한 autosave.run — 진행 중 저장을 기다리고 대기 변경을 버려 옛 편집본이 되돌린 시안을 덮지 않게. */
  run: Autosave["run"];
  /** 되돌린 시안(백엔드가 이미 저장). */
  onDone: (design: Design) => void;
  onClose: () => void;
};

/** 되돌리기 확인창(F7): 확인 뒤 projects.undo, 실패는 버튼 근처에(창은 그대로). */
export function UndoDialog({ id, name, run, onDone, onClose }: UndoProps) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const fail = (text: string) => {
    setError(text);
    setBusy(false);
  };
  const confirm = () => {
    setBusy(true);
    setError(null);
    // 없는 id(null)는 run 안에서 실패로 — run 이 성공으로 보고 저장됨 표시·대기 변경 버림을 하지 않게.
    run(async () => {
      const design = await projects.undo(id);
      if (design) return design;
      log.warn("editor projects_undo E_FILE_BROKEN missing=true");
      throw new AppError("E_FILE_BROKEN", "projects_undo E_FILE_BROKEN", { file: name });
    })
      .then((design) => {
        onDone(design);
        // 되돌리기 버튼이 꺼져 포커스를 잃으므로 수정 요청 입력칸으로(id 는 ChatPane 의 것).
        document.getElementById("edit-chat")?.focus();
      })
      .catch((e: unknown) => fail(formatError(toError(e))));
  };
  return (
    <EditConfirm
      title={format("L_EDIT_UNDO_TITLE")}
      text={format("I_EDIT_UNDO_CONFIRM")}
      yes={format("L_EDIT_UNDO")}
      no={format("L_CANCEL")}
      onYes={confirm}
      onNo={onClose}
      busy={busy}
      error={error}
      testId="undoDlg"
    />
  );
}
