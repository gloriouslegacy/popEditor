import { useCallback, useEffect, useState } from "react";
import { AppError, presets } from "../../ipc";
import { format, formatError } from "../../ui/messages";
import { PresetList } from "./PresetList";
import styles from "./PresetList.module.css";

/** 프리셋 관리 화면(F3): 목록 ↔ 편집 자리. 선택 null = 없음, "" = 새 프리셋(save 의 빈 id 규칙과 같음). */
export function PresetsScreen({ title }: { title: string }) {
  const [items, setItems] = useState<presets.PresetSummary[] | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  // 요청(목록 읽기·복제·삭제) 중 true: 버튼을 막아 같은 요청이 겹치지 않게 한다.
  const [busy, setBusy] = useState(true);

  const reload = useCallback(
    () =>
      presets.list().then((list) => {
        setItems(list);
        setError(null);
      }),
    [],
  );
  // ipc 실패는 formatError 문구로. AppError 가 아닌 값(버그)도 화면에 E_IPC 로 알리고 원래 값은 콘솔에 남긴다(메인 결정).
  const fail = useCallback((e: unknown) => {
    if (e instanceof AppError) return setError(formatError(e));
    console.error(e);
    setError(formatError({ code: "E_IPC", params: { cmd: "presets" } }));
  }, []);
  const run = (req: () => Promise<unknown>) => {
    setBusy(true);
    return req()
      .catch(fail)
      .finally(() => setBusy(false));
  };

  useEffect(() => {
    reload()
      .catch(fail)
      .finally(() => setBusy(false));
  }, [reload, fail]);

  const duplicate = (id: string) =>
    run(() =>
      presets
        .duplicate(id)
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

  return (
    <div className={styles.wrap}>
      <PresetList
        title={title}
        items={items}
        selected={selected}
        busy={busy}
        onSelect={setSelected}
        onAdd={() => setSelected("")}
        onDuplicate={duplicate}
        onRemove={remove}
      />
      <section className={styles.panel}>
        {error && (
          <p className={styles.error} role="alert">
            {error}
          </p>
        )}
        {/* 임시 편집 자리: E9b 에서 PresetForm 으로 교체. */}
        <p data-testid="editor">{selected === "" ? format("L_PRESET_NEW") : items?.find((p) => p.id === selected)?.name}</p>
      </section>
    </div>
  );
}
