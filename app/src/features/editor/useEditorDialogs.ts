import { useState } from "react";
import type { Design } from "../../domain";
import type { Opened } from "../../ipc";
import { format } from "../../ui/messages";
import type { useEditor } from "./useEditor";
import type { useProject } from "./useProject";

export type Dialog = "undo" | "reapply" | "template" | null;

/** 상단 막대 확인창(되돌리기·재적용·내 템플릿) 열림 상태와 결과 처리, 알림 줄 문구. handlers 는 Dialogs 에 펼친다. */
export function useEditorDialogs(editor: ReturnType<typeof useEditor>, project: ReturnType<typeof useProject>, partial: boolean) {
  const [dialog, setDialog] = useState<Dialog>(null);
  const [notice, setNotice] = useState("");
  // 방금 성공에 건너뛴 변경이 있으면 알림 줄에 한 번(I_EDIT_PARTIAL).
  const [seenPartial, setSeenPartial] = useState(false);
  if (partial !== seenPartial) {
    setSeenPartial(partial);
    if (partial) setNotice(format("I_EDIT_PARTIAL"));
  }
  const close = () => setDialog(null);
  const handlers = {
    close,
    done: (text: string) => {
      close();
      setNotice(text);
    },
    onUndone: (next: Design) => {
      editor.dispatch({ type: "reset", design: next });
      project.setCanUndo(false);
    },
    onReapplied: (next: Opened) => {
      project.setLoaded({ opened: next });
      project.setCanUndo(false);
    },
    onGone: () => project.setGone(true),
  };
  return { dialog, open: setDialog, notice, handlers };
}
