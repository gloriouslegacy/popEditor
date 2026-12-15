import { useEffect, useState } from "react";
import { useFontDeps, type FontSource } from "../../canvas";
import { asAppError, assetUrl, fonts, log, presets, templates, toAppError, type TemplateItem } from "../../ipc";
import { format, formatError } from "../../ui/messages";
import type { ScreenProps } from "../../ui/nav";
import { GenerateForm } from "./GenerateForm";
import { JobArea, useGenerateRun } from "./JobArea";
import { TemplateGallery } from "./TemplateGallery";
import styles from "./Generate.module.css";

/** 썸네일·결과 카드 공용 폰트 의존. 목록 실패 중 AppError 가 아닌 값(버그)만 E_IPC 로 한 줄(D6-1). */
export const fontSource: FontSource = {
  list: () => fonts.list().catch((e) => Promise.reject(asAppError(e, "fonts_list", "generate"))),
  layout: fonts.layout,
  assetUrl,
};

/** 시안 생성 화면(F5): 왼쪽 요청 폼, 오른쪽 상태(빈·진행·실패·결과)와 템플릿 갤러리. */
export function GenerateScreen({ title, navigate, openSettings: openSection }: ScreenProps) {
  const [presetList, setPresetList] = useState<presets.PresetSummary[] | null>(null);
  const [presetError, setPresetError] = useState<string | null>(null);
  const [pickedPreset, setPickedPreset] = useState<string | null>(null);
  const [tplList, setTplList] = useState<TemplateItem[] | null>(null);
  const [tplError, setTplError] = useState<string | null>(null);
  const [templateId, setTemplateId] = useState<string | null>(null);
  const layout = useFontDeps(fontSource);
  const run = useGenerateRun(templateId);
  const busy = run.job.state.phase === "running";
  const openSettings = () => navigate("settings");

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
          onSubmit={run.submit}
          onOpenSettings={openSettings}
          onOpenSkills={() => openSection?.("skills")}
          busy={busy}
          done={run.job.state.phase === "done"}
          goRef={run.goRef}
        />
      </fieldset>
      <div className={styles.work}>
        <JobArea run={run} layout={layout} onOpenSettings={openSettings} onOpen={(id) => navigate("editor", id)} />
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
