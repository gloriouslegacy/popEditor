import { useCallback, useEffect, useState, type ReactNode } from "react";
import { log, presets, toAppError } from "../../ipc";
import { formatError, getLanguage } from "../../ui/messages";
import { PresetForm } from "./PresetForm";
import { PresetActions, PresetHeading, PresetList } from "./PresetList";
import { PresetStatus } from "./PresetStatus";
import styles from "./PresetList.module.css";
import bar from "./PresetTabs.module.css";

/** 목록·선택과 요청(읽기·복제·삭제). 선택 null = 없음, "" = 새 프리셋(save 의 빈 id 규칙과 같음). */
function usePresets() {
  const [items, setItems] = useState<presets.PresetSummary[] | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  // 요청(목록 읽기·복제·삭제) 중 true: 버튼을 막아 같은 요청이 겹치지 않게 한다.
  const [busy, setBusy] = useState(true);
  const [savedAt, setSavedAt] = useState<Date | null>(null);

  const reload = useCallback(
    () =>
      presets.list().then((list) => {
        setItems(list);
        setError(null);
        return list;
      }),
    [],
  );
  // ipc 실패는 formatError 문구로(백엔드 오류는 백엔드가 이미 남김). AppError 가 아닌 값(버그)은 E_IPC 로 보이고 앱 로그에 한 줄(D6-1).
  const fail = useCallback((e: unknown) => {
    const err = toAppError(e, "presets");
    if (err !== e) log.error("presets E_IPC");
    setError(formatError(err));
  }, []);
  const run = (req: () => Promise<unknown>) => {
    setBusy(true);
    return req()
      .catch(fail)
      .finally(() => setBusy(false));
  };

  // 처음 열 때 목록 첫 항목을 고른다(목업 동작, 메인 결정).
  useEffect(() => {
    reload()
      .then((list) => setSelected((s) => s ?? list[0]?.id ?? null))
      .catch(fail)
      .finally(() => setBusy(false));
  }, [reload, fail]);

  const duplicate = (id: string) =>
    run(() =>
      presets
        .duplicate(id, getLanguage())
        .then((r) => setSelected(r?.preset.id ?? id))
        .then(reload),
    );
  const remove = (id: string) =>
    run(() =>
      presets
        .remove(id)
        .then(() => setSelected(null))
        .then(reload),
    );
  // 저장 알림은 다시 읽은 목록과 함께 띄워 개수가 새 값이게 한다(F28).
  const saved = (id: string) =>
    run(() =>
      reload().then(() => {
        setSavedAt(new Date());
        setSelected(id);
      }),
    );

  return { items, selected, setSelected, error, busy, fail, duplicate, remove, saved, savedAt };
}

/** 프리셋 관리 화면(F3): 왼쪽 목록, 오른쪽 늘 보이는 위 막대(이름·크기·삭제·복제·저장)와 편집 폼. */
export function PresetsScreen({ title }: { title: string }) {
  const { items, selected, setSelected, error, busy, fail, duplicate, remove, saved, savedAt } = usePresets();
  // 폼 저장 중 true: 목록 조작(선택·추가·복제·삭제)을 막아 저장과 겹치지 않게 한다.
  const [saving, setSaving] = useState(false);
  const [confirming, setConfirming] = useState(false);
  const select = (id: string) => {
    setConfirming(false);
    setSelected(id);
  };

  const alert = error && (
    <p className={styles.error} role="alert">
      {error}
    </p>
  );
  const current = items?.find((p) => p.id === selected);
  const top = (save: ReactNode) => (
    <>
      <div className={bar.bar}>
        <PresetHeading current={current} isNew={selected === ""} />
        <PresetActions
          current={current}
          busy={busy || saving}
          confirming={confirming}
          onConfirm={setConfirming}
          onDuplicate={duplicate}
          onRemove={remove}
        />
        {save}
      </div>
      {alert}
    </>
  );
  return (
    <div className={styles.wrap}>
      <PresetList title={title} items={items} selected={selected} busy={busy || saving} onSelect={select} />
      <section className={styles.panel}>
        {selected === null ? (items?.length === 0 ? alert : top(null)) :<PresetForm id={selected} onSaved={saved} onError={fail} onSaving={setSaving} disabled={busy} top={top} />}
      </section>
      {items && <PresetStatus count={items.length} savedAt={savedAt} />}
    </div>
  );
}
