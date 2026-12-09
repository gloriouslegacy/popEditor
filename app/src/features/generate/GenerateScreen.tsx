import { useEffect, useRef, useState } from "react";
import { log, presets, templates, toAppError, type TemplateItem } from "../../ipc";
import { format, formatError } from "../../ui/messages";
import type { ScreenProps } from "../../ui/nav";
import { FailPanel } from "./FailPanel";
import { GenerateForm } from "./GenerateForm";
import { ProgressPanel } from "./ProgressPanel";
import { TemplateGallery } from "./TemplateGallery";
import { useGenerateJob, type JobState } from "./useGenerateJob";
import { useLayoutDeps } from "./useLayoutDeps";
import styles from "./Generate.module.css";

/** 늘 있는 읽어 주는 줄의 글. 진행·실패는 아래 묶음이 같은 내용을 보이므로 줄은 화면에서 감춘다. */
function statusText(s: JobState): string {
  if (s.phase === "idle") return format(s.cancelled ? "E_CANCELLED" : "I_GEN_READY");
  if (s.phase === "running") return format(s.retrying ? "I_GEN_RETRYING" : "I_GEN_RUNNING");
  // shortcut: 결과 카드(ResultGallery)는 H29 — 그때 이 자리에 카드를, M/N 문구는 F5 대로.
  return s.phase === "done" ? format("I_GEN_DONE", { n: s.designs.length }) : "";
}

/** 시안 생성 화면(F5): 왼쪽 요청 폼, 오른쪽 상태(빈·진행·실패·결과)와 템플릿 갤러리. */
export function GenerateScreen({ title, navigate }: ScreenProps) {
  const [presetList, setPresetList] = useState<presets.PresetSummary[] | null>(null);
  const [presetError, setPresetError] = useState<string | null>(null);
  const [pickedPreset, setPickedPreset] = useState<string | null>(null);
  const [tplList, setTplList] = useState<TemplateItem[] | null>(null);
  const [tplError, setTplError] = useState<string | null>(null);
  const [templateId, setTemplateId] = useState<string | null>(null);
  const layout = useLayoutDeps();
  const job = useGenerateJob();
  const { state } = job;
  const busy = state.phase === "running";
  const openSettings = () => navigate("settings");
  const goRef = useRef<HTMLButtonElement>(null);
  const wasRunning = useRef(false);

  // 진행이 취소·결과로 끝나면 포커스를 '시안 만들기'로(실패는 FailPanel 이 옮긴다). 전환 때만 옮긴다.
  useEffect(() => {
    if (wasRunning.current && (state.phase === "idle" || state.phase === "done")) goRef.current?.focus();
    wasRunning.current = state.phase === "running";
  }, [state.phase]);

  // 백엔드 오류는 백엔드가 이미 남긴다. AppError 가 아닌 값(버그)만 E_IPC 로 앱 로그에 한 줄(D6-1).
  useEffect(() => {
    presets
      .list()
      .then(setPresetList)
      .catch((e: unknown) => {
        const err = toAppError(e, "presets_list");
        if (err !== e) log.error("generate presets_list E_IPC");
        setPresetError(formatError(err));
      });
    templates
      .list()
      .then(setTplList)
      .catch((e: unknown) => {
        const err = toAppError(e, "templates_list");
        if (err !== e) log.error("generate templates_list E_IPC");
        setTplError(formatError(err));
      });
  }, []);

  // 폼과 같은 규칙: 고른 프리셋이 목록에 없으면 첫 항목.
  const preset = presetList?.find((p) => p.id === pickedPreset) ?? presetList?.[0];

  return (
    <div className={styles.wrap}>
      {/* 진행 중에는 폼 전체를 잠근다(만들기 버튼 포함). 폼은 늘 붙어 있어 입력·첨부가 실패·취소 뒤에도 그대로다. */}
      <fieldset className={styles.lock} disabled={busy}>
        <GenerateForm
          title={title}
          presetList={presetList}
          presetError={presetError}
          onPresetChange={setPickedPreset}
          onSubmit={(input) => job.start({ ...input, templateId, provider: input.provider ?? "auto" })}
          onOpenSettings={openSettings}
          goRef={goRef}
        />
      </fieldset>
      <div className={styles.work}>
        <section className={busy || state.phase === "failed" ? styles.vh : styles.state}>
          <p className={styles.empty} data-testid="state" role="status">
            {statusText(state)}
          </p>
        </section>
        {state.phase === "running" && <ProgressPanel state={state} onCancel={job.cancel} />}
        {state.phase === "failed" && <FailPanel state={state} onRetry={job.retry} onOpenSettings={openSettings} />}
        {tplError ? (
          <section className={styles.state} data-testid="tplError" role="alert">
            <p className={styles.err}>{format("I_TPL_LIST_FAILED")}</p>
            <p className={styles.err}>{tplError}</p>
          </section>
        ) : (
          tplList &&
          layout && (
            <TemplateGallery
              templates={tplList}
              presetOrientation={preset?.orientation ?? null}
              selectedId={templateId}
              onSelect={setTemplateId}
              layout={layout}
            />
          )
        )}
      </div>
    </div>
  );
}
