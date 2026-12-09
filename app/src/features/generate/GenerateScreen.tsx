import { useEffect, useState } from "react";
import { log, presets, toAppError } from "../../ipc";
import { format, formatError } from "../../ui/messages";
import type { ScreenProps } from "../../ui/nav";
import { GenerateForm } from "./GenerateForm";
import styles from "./Generate.module.css";

// shortcut: 만들기 버튼은 콜백까지만, 생성 작업(jobs.generate) 연결은 H28 에서 바꾼다.
const startJob = () => {};

/** 시안 생성 화면(F5): 왼쪽 요청 폼, 오른쪽 상태(빈·진행·실패·결과)와 템플릿 갤러리. */
export function GenerateScreen({ title }: ScreenProps) {
  const [presetList, setPresetList] = useState<presets.PresetSummary[] | null>(null);
  const [presetError, setPresetError] = useState<string | null>(null);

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
  }, []);

  return (
    <div className={styles.wrap}>
      <GenerateForm title={title} presetList={presetList} presetError={presetError} onSubmit={startJob} />
      <div className={styles.work}>
        <p className={styles.empty} data-testid="state" role="status">
          {format("I_GEN_READY")}
        </p>
        {/* 템플릿 갤러리 자리(TemplateGallery, H26) */}
      </div>
    </div>
  );
}
