import { useCallback, useEffect, useRef, useState } from "react";
import type { AiOverview, jobs } from "../../ipc";
import { format } from "../../ui/messages";
import { ModelEffortField, ProviderField } from "../generate";
import styles from "./Chat.module.css";

interface Props {
  /** settings 의 AI 개요(null = 아직 못 받음). */
  overview: AiOverview | null;
  /** 이번 요청의 제공자 id(null = 고를 제공자 없음). */
  provider: string | null;
  /** 이번 요청만 바꾼 모델·강도(provider 의 것만). null = 설정값 그대로. */
  choice: jobs.GenerateChoice | null;
  onProvider: (id: string) => void;
  onChoice: (choice: jobs.GenerateChoice) => void;
  /** 작업 중(칩을 끈다). */
  disabled: boolean;
  /** 제공자 오류 줄 id(칩 설명). */
  describedBy?: string;
}

/**
 * 입력칸 안 제공자·모델 칩(F7 입력): `<제공자> · <모델>` 을 보이고, 누르면 제공자·모델·추론 강도 팝업.
 * 규칙은 생성 화면 ProviderField·ModelEffortField 그대로(설정 저장 안 함). Esc·바깥 클릭으로 닫고 포커스는 칩으로.
 */
export function ModelChip({ overview, provider, choice, onProvider, onChoice, disabled, describedBy }: Props) {
  const [open, setOpen] = useState(false);
  const wrap = useRef<HTMLDivElement>(null);
  const chip = useRef<HTMLButtonElement>(null);
  const shown = open && !disabled;
  const pending = !overview || overview.badge === "checking";
  const row = overview?.rows.find((r) => r.id === provider) ?? null;
  const model = (choice ?? row?.choice)?.model ?? format("L_AI_MODEL_DEFAULT");
  const label = row ? format("L_EDIT_CHIP", { provider: row.displayName, model }) : format(pending ? "L_AI_BADGE_CHECKING" : "L_AI_BADGE_NONE");

  // 포커스가 팝업 안이거나 갈 곳이 없을 때만 칩으로 돌린다(바깥 입력칸을 눌렀으면 그대로).
  const close = useCallback(() => {
    const at = document.activeElement;
    setOpen(false);
    if (!at || at === document.body || wrap.current?.contains(at)) chip.current?.focus();
  }, []);

  useEffect(() => {
    if (!shown) return;
    wrap.current?.querySelector<HTMLElement>("[role=dialog] select")?.focus();
    const onDoc = (e: MouseEvent) => {
      if (!wrap.current?.contains(e.target as Node)) close();
    };
    document.addEventListener("click", onDoc);
    return () => document.removeEventListener("click", onDoc);
  }, [shown, close]);

  return (
    <div ref={wrap}>
      <button
        ref={chip}
        type="button"
        data-testid="modelChip"
        className={styles.chip}
        disabled={disabled}
        aria-haspopup="dialog"
        aria-expanded={shown}
        aria-controls={shown ? "edit-model-pop" : undefined}
        aria-describedby={describedBy}
        onClick={() => (shown ? close() : setOpen(true))}
      >
        {label}
      </button>
      {shown && (
        <div
          id="edit-model-pop"
          role="dialog"
          aria-label={format("L_EDIT_CHIP_DIALOG")}
          className={styles.pop}
          onKeyDown={(e) => {
            if (e.key !== "Escape") return;
            e.stopPropagation();
            close();
          }}
        >
          <ProviderField overview={overview} value={provider} error={null} onChange={(id) => id && onProvider(id)} allowAuto={false} />
          <ModelEffortField row={row} pending={pending} value={choice} onChange={onChoice} />
        </div>
      )}
    </div>
  );
}
