import { formatTime } from "../../ui/format";
import { format, formatError } from "../../ui/messages";
import { useSaveState } from "./useAutosave";
import styles from "./Editor.module.css";

/** 상태줄 왼쪽 자동 저장 상태: 저장 중 / 자동 저장됨 오후 3:04 / 실패 코드와 문구. 저장 전에는 비어 있다. */
export function SaveStatus() {
  const s = useSaveState();
  if (s.status === "idle") return null;
  if (s.status === "error") return <span className={styles.err}>{formatError(s.error)}</span>;
  return <span>{s.status === "saving" ? format("I_AUTOSAVE_SAVING") : format("I_AUTOSAVE_SAVED", { time: formatTime(s.savedAt) })}</span>;
}
