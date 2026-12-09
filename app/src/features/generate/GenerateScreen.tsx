import { useEffect, useState, type ChangeEvent } from "react";
import { log, presets, templates, toAppError, type TemplateItem } from "../../ipc";
import { format, formatError } from "../../ui/messages";
import type { ScreenProps } from "../../ui/nav";
import { GenerateForm } from "./GenerateForm";
import type { GenerateInput } from "./generateDraft";
import { TemplateGallery } from "./TemplateGallery";
import { useLayoutDeps } from "./useLayoutDeps";
import styles from "./Generate.module.css";

// shortcut: 문구를 임시 상수로 둠(messages.ko.json 은 다른 발주가 고치는 중), 키를 카탈로그로 옮기면 format 으로 바꾼다.
const TPL_FAIL = "템플릿 목록을 불러오지 못했습니다.";

/** 만들기 요청. templateId null = 프롬프트로 자동 선택. */
type Request = GenerateInput & { templateId: string | null };

// shortcut: 만들기 버튼은 요청을 남기기까지만, 생성 작업(jobs.generate) 연결은 H28 에서 바꾼다.
const startJob = (r: Request) => log.info(`generate submit count=${r.count} template=${r.templateId ?? "auto"}`);

/** 시안 생성 화면(F5): 왼쪽 요청 폼, 오른쪽 상태(빈·진행·실패·결과)와 템플릿 갤러리. */
export function GenerateScreen({ title }: ScreenProps) {
  const [presetList, setPresetList] = useState<presets.PresetSummary[] | null>(null);
  const [presetError, setPresetError] = useState<string | null>(null);
  const [pickedPreset, setPickedPreset] = useState<string | null>(null);
  const [tplList, setTplList] = useState<TemplateItem[] | null>(null);
  const [tplError, setTplError] = useState<string | null>(null);
  const [templateId, setTemplateId] = useState<string | null>(null);
  const layout = useLayoutDeps();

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
  // shortcut: 폼이 고른 프리셋을 위로 알려 주지 않아 프리셋 칸(#gen-preset)의 change 를 여기서 받는다, 폼에 onPresetChange 가 생기면 그것으로 바꾼다.
  const watchPreset = (e: ChangeEvent<HTMLDivElement>) => {
    const t = e.target as unknown as HTMLSelectElement;
    if (t.id === "gen-preset") setPickedPreset(t.value);
  };

  return (
    <div className={styles.wrap} onChange={watchPreset}>
      <GenerateForm title={title} presetList={presetList} presetError={presetError} onSubmit={(input) => startJob({ ...input, templateId })} />
      <div className={styles.work}>
        <section className={styles.state}>
          <p className={styles.empty} data-testid="state" role="status">
            {format("I_GEN_READY")}
          </p>
        </section>
        {tplError ? (
          <section className={styles.state} data-testid="tplError">
            <p className={styles.err}>{TPL_FAIL}</p>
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
