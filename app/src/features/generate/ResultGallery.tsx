import { useEffect, useRef, useState } from "react";
import type { LayoutDeps } from "../../canvas";
import { assetUrl, log, projects, toAppError, type ProjectAttachment } from "../../ipc";
import { Icon } from "../../ui/Icon";
import { format, formatError, getLanguage } from "../../ui/messages";
import { markOpened, openedId, select, usePicked, type ResultList } from "./resultStore";
import type { JobState } from "./useGenerateJob";
import { VariantCard } from "./VariantCard";
import styles from "./ResultGallery.module.css";

export type DoneState = Extract<JobState, { phase: "done" }>;

/** 결과를 낸 요청의 값 중 프로젝트 생성에 다시 보낼 것(F10 이름 기본값의 원천 프롬프트, 첨부 원래 정보). */
export type SentRequest = { prompt: string; attachments: ProjectAttachment[] };

/** 결과 한 줄(F5): 전부 성공이면 개수, 일부만이면 `<N>개 중 <M>개를 만들었습니다`. */
export function resultText(r: Pick<ResultList, "requested" | "designs">): string {
  const m = r.designs.length;
  return m < r.requested ? format("I_GEN_PARTIAL", { n: r.requested, m }) : format("I_GEN_DONE", { n: m });
}

interface Props {
  result: ResultList;
  sent: SentRequest;
  layout: LayoutDeps;
  /** 프로젝트를 만든 뒤 편집기로. */
  onOpen: (projectId: string) => void;
  /** 방금 이 목록이 생성 결과로 왔는가(그때만 첫 카드로 포커스 — 탭을 오가 다시 그릴 때는 옮기지 않음). */
  focusFirst: boolean;
}

/** 시안으로 편집기 열기: 그 시안으로 만든 프로젝트가 아직 있으면 그것을, 없으면(지움·처음) 새로 만든다(T19.3). */
function useEdit({ result, sent, onOpen }: Omit<Props, "layout" | "focusFirst">) {
  const [creating, setCreating] = useState(false);
  const [error, setError] = useState<string | null>(null);
  // 렌더 전 두 번째 누름(더블클릭의 선택과 겹침 포함)도 막는다(같은 시안으로 프로젝트가 둘 생기지 않게).
  const busy = useRef(false);

  const edit = (picked: number | null) => {
    if (busy.current || picked === null) return;
    busy.current = true;
    setCreating(true);
    setError(null);
    const { designs } = result;
    const fail = (command: string) => (e: unknown) => {
      // 백엔드 오류는 백엔드가 이미 남긴다. AppError 가 아닌 값(버그)만 E_IPC 로 한 줄(D6-1).
      const err = toAppError(e, command);
      if (err !== e) log.error(`generate ${command} E_IPC`);
      busy.current = false;
      setCreating(false);
      setError(formatError(err));
    };
    const create = () => {
      const v = designs[picked];
      const request = { preset: result.preset, design: v.design, attachments: sent.attachments, templateId: v.templateId, provider: result.provider.id, prompt: sent.prompt };
      projects.create(request, getLanguage()).then((meta) => {
        markOpened(designs, picked, meta.id);
        onOpen(meta.id);
      }, fail("projects_create"));
    };
    const prev = openedId(designs, picked);
    if (prev === undefined) return create();
    projects.open(prev).then((found) => (found ? onOpen(prev) : create()), fail("projects_open"));
  };
  return { creating, error, edit };
}

/**
 * 시안 비교(F5 #variants #rinfo, F19): 카드를 누르면 그 카드만 고르고(선택은 resultStore 에 남음),
 * `이 시안으로 편집`(또는 카드 더블클릭)을 누르면 고른 시안으로 프로젝트를 만들어(F10) 편집기로 간다. 만드는 중에는 버튼을 잠근다.
 */
export function ResultGallery({ result, sent, layout, onOpen, focusFirst }: Props) {
  const first = useRef<HTMLButtonElement>(null);
  const picked = usePicked(result.designs);
  const { creating, error, edit } = useEdit({ result, sent, onOpen });

  useEffect(() => {
    if (focusFirst) first.current?.focus();
  }, [focusFirst]);

  const logos = result.preset.brand.logos;
  const urlOf = (key: string) => assetUrl(logos.includes(key) ? "preset" : "tmp", key);

  return (
    <section className={styles.result} data-testid="result">
      <div className={styles.head}>
        <h2>{format("L_RESULT_TITLE")}</h2>
        <span className={`${styles.info} ${styles.grow}`} data-testid="rinfo">
          {resultText(result)}
        </span>
        {/* live 영역은 늘 두고, 빌 때는 화면에서만 감춘다(display:none 이면 첫 알림을 놓칠 수 있다). */}
        <span className={creating ? styles.info : "vh"} aria-live="polite" data-testid="creating">
          {creating ? format("I_PROJECT_CREATING") : ""}
        </span>
        <button
          type="button"
          className={styles.primary}
          disabled={picked === null || creating}
          onClick={() => edit(picked)}
          data-testid="edit"
        >
          {format("L_RESULT_EDIT")}
        </button>
      </div>
      {error && (
        <div role="alert" data-testid="createError">
          <p className={styles.err}>{format("I_PROJECT_CREATE_FAILED")}</p>
          <p className={styles.err}>{error}</p>
        </div>
      )}
      <p className={styles.info} data-testid="pickHint">
        {picked === null ? format("I_RESULT_PICK") : format("I_RESULT_PICKED", { letter: String.fromCharCode(65 + picked) })}
      </p>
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
            picked={picked === i}
            onPick={() => select(result.designs, i)}
            onEdit={() => edit(i)}
          />
        ))}
      </div>
    </section>
  );
}

/** 시안 비교 목록이 아직 없을 때(F21 목업 #none). 편집 버튼은 목록이 있을 때만이라 여기에는 주 버튼이 없다. */
export function ResultEmpty() {
  return (
    <section className={styles.result} data-testid="resultEmpty">
      <div className={styles.head}>
        <h2>{format("L_RESULT_TITLE")}</h2>
      </div>
      <div className={styles.none}>
        <Icon name="spark" />
        <h3>{format("I_GEN_EMPTY_TITLE")}</h3>
        <p className={styles.info}>{format("I_GEN_EMPTY_HINT")}</p>
      </div>
    </section>
  );
}
