import { useEffect, useRef, useState } from "react";
import type { LayoutDeps } from "../../canvas";
import { assetUrl, log, projects, toAppError, type ProjectAttachment } from "../../ipc";
import { format, formatError, getLanguage } from "../../ui/messages";
import type { JobState } from "./useGenerateJob";
import { VariantCard } from "./VariantCard";
import styles from "./ResultGallery.module.css";

export type DoneState = Extract<JobState, { phase: "done" }>;

/** 결과를 낸 요청의 값 중 프로젝트 생성에 다시 보낼 것(F10 이름 기본값의 원천 프롬프트, 첨부 원래 정보). */
export type SentRequest = { prompt: string; attachments: ProjectAttachment[] };

/** 결과 한 줄(F5): 전부 성공이면 개수, 일부만이면 `<N>개 중 <M>개를 만들었습니다`. */
export function resultText(r: DoneState): string {
  const m = r.designs.length;
  return m < r.requested ? format("I_GEN_PARTIAL", { n: r.requested, m }) : format("I_GEN_DONE", { n: m });
}

interface Props {
  result: DoneState;
  sent: SentRequest;
  layout: LayoutDeps;
  /** 프로젝트를 만든 뒤 편집기로. */
  onOpen: (projectId: string) => void;
}

/** 시안 비교(F5 #variants #rinfo): 카드를 고르면 그 시안으로 프로젝트를 만들고(F10) 편집기로 간다. 만드는 중에는 모든 카드를 잠근다. */
export function ResultGallery({ result, sent, layout, onOpen }: Props) {
  const [picking, setPicking] = useState(false);
  const [error, setError] = useState<string | null>(null);
  // 렌더 전 두 번째 클릭도 막는다(같은 시안으로 프로젝트가 둘 생기지 않게).
  const busy = useRef(false);
  const first = useRef<HTMLButtonElement>(null);

  // 결과가 오면 포커스를 첫 카드로.
  useEffect(() => first.current?.focus(), []);

  const logos = result.preset.brand.logos;
  const urlOf = (key: string) => assetUrl(logos.includes(key) ? "preset" : "tmp", key);

  const pick = (i: number) => {
    if (busy.current) return;
    busy.current = true;
    setPicking(true);
    setError(null);
    const v = result.designs[i];
    const request = { preset: result.preset, design: v.design, attachments: sent.attachments, templateId: v.templateId, provider: result.provider.id, prompt: sent.prompt };
    projects.create(request, getLanguage()).then(
      (meta) => onOpen(meta.id),
      (e: unknown) => {
        // 백엔드 오류는 백엔드가 이미 남긴다. AppError 가 아닌 값(버그)만 E_IPC 로 한 줄(D6-1).
        const err = toAppError(e, "projects_create");
        if (err !== e) log.error("generate projects_create E_IPC");
        busy.current = false;
        setPicking(false);
        setError(formatError(err));
      },
    );
  };

  return (
    <section className={styles.result} data-testid="result">
      <div className={styles.head}>
        <h2>{format("L_RESULT_TITLE")}</h2>
        <span className={styles.info} data-testid="rinfo">
          {resultText(result)}
        </span>
      </div>
      <p>{format("I_RESULT_PICK")}</p>
      <div className={styles.cards}>
        {result.designs.map((v, i) => (
          <VariantCard
            key={i}
            ref={i === 0 ? first : undefined}
            variant={v}
            index={i}
            provider={result.provider.name}
            urlOf={urlOf}
            layout={layout}
            locked={picking}
            onPick={() => pick(i)}
          />
        ))}
      </div>
      {/* live 영역은 늘 두고, 빌 때는 화면에서만 감춘다(display:none 이면 첫 알림을 놓칠 수 있다). */}
      <p className={picking ? styles.info : "vh"} aria-live="polite" data-testid="creating">
        {picking ? format("I_PROJECT_CREATING") : ""}
      </p>
      {error && (
        <div role="alert" data-testid="createError">
          <p className={styles.err}>{format("I_PROJECT_CREATE_FAILED")}</p>
          <p className={styles.err}>{error}</p>
        </div>
      )}
    </section>
  );
}
