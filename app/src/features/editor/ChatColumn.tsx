import { useEffect, useRef, useState } from "react";
import type { ChatEntry, ProjectMeta } from "../../domain";
import { AppError, log, projects } from "../../ipc";
import { format, formatError } from "../../ui/messages";
import { ChatPane } from "./ChatPane";
import { EditConfirm } from "./EditConfirm";
import type { Autosave } from "./useAutosave";
import type { useEditor } from "./useEditor";
import { useEditJob } from "./useEditJob";

type AiEditOptions = {
  projectId: string;
  meta: ProjectMeta;
  editor: ReturnType<typeof useEditor>;
  /** 직렬화한 autosave.run(useProject). */
  run: Autosave["run"];
  setCanUndo: (canUndo: boolean) => void;
  reloadHistory: () => void;
};

/**
 * useEditJob 을 편집기에 잇는다(F7). 결과 적용 = run 안에서 recordEdit → 시안 교체(저장 안 함 — 백엔드가 이미 씀) → 되돌리기 켬 → 기록 다시 읽기.
 * run 이 진행 중 저장을 기다리고 대기 변경을 버려 옛 편집본이 결과를 덮지 않는다. error = 훅이 직접 보낸 기록의 저장 실패(한 줄).
 */
export function useAiEdit({ projectId, meta, editor, run, setCanUndo, reloadHistory }: AiEditOptions) {
  const [error, setError] = useState<string | null>(null);
  const { design, rev, selected } = editor.state;
  const job = useEditJob({
    projectId,
    preset: meta.preset,
    design,
    rev,
    selected,
    onApply: (after, record) =>
      run(async () => {
        if (!(await projects.recordEdit(projectId, record))) {
          log.warn("editor projects_record_edit E_FILE_BROKEN missing=true");
          throw new AppError("E_FILE_BROKEN", "projects_record_edit E_FILE_BROKEN", { file: meta.name });
        }
        editor.dispatch({ type: "reset", design: after });
        setCanUndo(true);
        setError(null);
        reloadHistory();
      }),
    onRecorded: (e) => {
      setError(e ? formatError(e) : null);
      if (!e) reloadHistory();
    },
  });
  const partial = job.state.phase === "idle" && job.state.partial;
  return { ...job, error, partial };
}

type ColumnProps = {
  ai: ReturnType<typeof useAiEdit>;
  entries: ChatEntry[];
  lastProvider: string | null;
  hasImage: boolean;
  onOpenSettings: () => void;
  /** 설정 창 스킬 절 열기(F15 합계 초과 안내). */
  onOpenSkills: () => void;
};

/** 왼쪽 단(AI 대화). 작업이 끝나면 포커스를 수정 요청 입력칸으로(다른 칸에서 편집 중이면 그대로). */
export function ChatColumn({ ai, entries, lastProvider, hasImage, onOpenSettings, onOpenSkills }: ColumnProps) {
  const box = useRef<HTMLDivElement>(null);
  const wasBusy = useRef(false);
  useEffect(() => {
    const at = document.activeElement;
    const lost = !at || at === document.body || box.current?.contains(at);
    // 입력칸 id 는 ChatPane 의 것(라벨 htmlFor 와 같음).
    if (wasBusy.current && !ai.busy && lost) document.getElementById("edit-chat")?.focus();
    wasBusy.current = ai.busy;
  }, [ai.busy]);
  return (
    <div ref={box} data-testid="chatPane">
      <ChatPane
        entries={entries}
        lastProvider={lastProvider}
        hasImage={hasImage}
        text={ai.text}
        onText={ai.setText}
        chips={ai.chips}
        onChips={ai.setChips}
        busy={ai.busy}
        elapsed={ai.elapsed}
        fail={ai.fail}
        onSend={ai.send}
        onCancel={ai.state.phase === "running" ? ai.cancel : null}
        onRetry={ai.retry}
        onOpenSettings={onOpenSettings}
        onOpenSkills={onOpenSkills}
      />
    </div>
  );
}

/** 덮어쓰기 확인창(F7, useEditJob confirm 상태). 모달은 DOM 순서로 위에 그려지므로 편집 화면 맨 뒤에 둔다(캔버스보다 뒤). */
export function OverwriteConfirm({ ai }: { ai: ReturnType<typeof useAiEdit> }) {
  if (ai.state.phase !== "confirm") return null;
  return (
    <EditConfirm
      title={format("L_EDIT_OVERWRITE_TITLE")}
      text={format("I_EDIT_OVERWRITE")}
      yes={format("L_YES")}
      no={format("L_NO")}
      onYes={() => ai.confirm(true)}
      onNo={() => ai.confirm(false)}
      testId="overwriteDlg"
    />
  );
}
