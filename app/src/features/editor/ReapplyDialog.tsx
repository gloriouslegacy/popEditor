import { useState } from "react";
import type { ProjectMeta } from "../../domain";
import { log, presets, projects, type Opened } from "../../ipc";
import { format, formatError } from "../../ui/messages";
import { Modal } from "../../ui/Modal";
import type { Autosave } from "./useAutosave";
import { brokenText, toError } from "./useProject";
import styles from "./Editor.module.css";

type ReapplyProps = {
  id: string;
  meta: ProjectMeta;
  run: Autosave["run"];
  onDone: (o: Opened) => void;
  onGone: () => void;
  onClose: () => void;
};

/**
 * 최신 프리셋 다시 적용 확인창(F10 #reapplyPreset). 확인 뒤 presets.get → projects.reapply, 실패는 적용 버튼 근처에.
 * 흐름은 autosave.run 안에서 — 진행 중 저장을 기다리고 대기 변경·재시도를 버려 옛 편집본이 재적용 결과를 덮지 않게.
 */
export function ReapplyDialog({ id, meta, run, onDone, onGone, onClose }: ReapplyProps) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const fail = (text: string) => {
    setError(text);
    setBusy(false);
  };
  const confirm = () => {
    setBusy(true);
    setError(null);
    run(() =>
      presets.get(meta.presetSourceId).then((latest) => {
        if (!latest) return onGone();
        return projects.reapply(id, latest).then((result) => {
          if (result) return onDone(result);
          log.warn("editor projects_reapply E_FILE_BROKEN missing=true");
          fail(brokenText(meta.name));
        });
      }),
    ).catch((e: unknown) => fail(formatError(toError(e))));
  };
  return (
    <Modal title={format("L_EDITOR_REAPPLY")} onClose={busy ? () => {} : onClose} testId="reapplyDlg">
      <p className={styles.body}>{format("I_EDITOR_REAPPLY_CONFIRM", { name: meta.preset.name })}</p>
      {error && (
        <p className={styles.err} role="alert">
          {error}
        </p>
      )}
      <div className={styles.row}>
        <button type="button" className={styles.btn} onClick={onClose} disabled={busy}>
          {format("L_CANCEL")}
        </button>
        <button type="button" className={styles.primary} onClick={confirm} disabled={busy}>
          {format("L_APPLY")}
        </button>
      </div>
    </Modal>
  );
}

/** 여는 중(error 없음) 또는 열기 실패. */
export function NotOpen({ title, error }: { title: string; error?: string }) {
  return (
    <div className={styles.screen}>
      <div className={styles.bar}>
        <h1>{title}</h1>
      </div>
      {error ? (
        <div className={styles.fail} role="alert">
          <p>{format("I_EDITOR_OPEN_FAILED")}</p>
          <p className={styles.err}>{error}</p>
        </div>
      ) : (
        <p className={`${styles.fail} ${styles.notice}`} role="status">
          {format("I_EDITOR_LOADING")}
        </p>
      )}
    </div>
  );
}
