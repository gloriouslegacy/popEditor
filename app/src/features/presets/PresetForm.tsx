import { useEffect, useRef, useState } from "react";
import { AppError, log, presets } from "../../ipc";
import { format } from "../../ui/messages";
import { BrandKit } from "./BrandKit";
import { OutputFields, ResolutionFields, SafeFields, TextInput, type Section } from "./FormFields";
import { FORM_FIELDS, checkDraft, errorText, fromValidate, newPreset, previewOf, toDraft, toPreset, type Check, type Draft } from "./presetDraft";
import { Preview } from "./Preview";
import styles from "./PresetForm.module.css";

const DEBOUNCE_MS = 300;
const NO_CHECK: Check = { errors: {}, warnings: [], example: null };

interface Props {
  /** "" = 새 프리셋(기본값). 선택이 바뀌면 화면이 key 로 새로 만든다. */
  id: string;
  onSaved: (id: string) => void;
  onError: (e: unknown) => void;
  /** 저장 시작 true·끝 false: 화면이 저장 중 목록 조작을 막는다. */
  onSaving: (saving: boolean) => void;
  /** 화면 요청(목록 읽기·복제·삭제) 중이면 저장을 막는다. */
  disabled: boolean;
}

/** id 의 프리셋을 읽어 Draft 로(새 프리셋은 기본값). 실패·없음은 onError. */
function useDraft(id: string, onError: (e: unknown) => void) {
  const [draft, setDraft] = useState<Draft | null>(null);
  useEffect(() => {
    let live = true;
    (id === "" ? Promise.resolve(newPreset()) : presets.get(id))
      .then((p) => {
        if (!p) {
          // 목록에 있던 id 를 백엔드가 못 찾음 — 백엔드는 정상 응답이라 남기지 않으니 화면이 ERROR 한 줄(D6-1, E_IPC)
          log.error("presets_get null");
          throw new AppError("E_IPC", "presets_get null", { cmd: "presets_get" });
        }
        if (live) setDraft(toDraft(p));
      })
      .catch((e) => live && onError(e));
    return () => {
      live = false;
    };
  }, [id, onError]);
  return [draft, setDraft] as const;
}

/** 입력이 멎고 300ms 뒤 presets.validate. 요청 순번으로 오래된 응답은 버린다. 즉시 검사에 걸리면 부르지 않는다. */
function useCheck(draft: Draft | null, invalid: boolean, onError: (e: unknown) => void) {
  const [check, setCheck] = useState<Check | null>(null);
  const seq = useRef(0);
  useEffect(() => {
    const n = ++seq.current;
    if (!draft) return;
    const timer = setTimeout(() => {
      if (invalid) return setCheck(null);
      presets.validate(toPreset(draft)).then(
        (r) => n === seq.current && setCheck(fromValidate(r)),
        (e) => n === seq.current && onError(e),
      );
    }, DEBOUNCE_MS);
    return () => clearTimeout(timer);
  }, [draft, invalid, onError]);
  return [check, setCheck] as const;
}

/** 프리셋 편집 폼(F3): 즉시 검사·validate 결과·저장. */
export function PresetForm({ id, onSaved, onError, onSaving, disabled }: Props) {
  const [draft, setDraft] = useDraft(id, onError);
  const local = draft ? checkDraft(draft) : {};
  const invalid = Object.keys(local).length > 0;
  const [check, setCheck] = useCheck(draft, invalid, onError);
  // 저장 중 true: 버튼을 막아 연속 클릭에도 save 를 한 번만 부른다.
  const [saving, setSaving] = useState(false);
  if (!draft) return null;

  const c = check ?? NO_CHECK;
  const s: Section = {
    draft,
    errors: { ...c.errors, ...local },
    setText: (t) => setDraft({ ...draft, text: { ...draft.text, ...t } }),
    patch: (p) => setDraft({ ...draft, preset: { ...draft.preset, ...p } }),
  };
  const other = Object.entries(c.errors).filter(([f]) => !FORM_FIELDS.has(f));

  const mark = (on: boolean) => {
    setSaving(on);
    onSaving(on);
  };
  const save = () => {
    mark(true);
    presets
      .save(toPreset(draft))
      .then((r) => {
        setCheck({ ...c, errors: {}, warnings: r.warnings.map(errorText) });
        onSaved(r.preset.id);
      })
      .catch((e) => {
        // 칸이 있는 오류(E_DUP_NAME 등)는 그 칸에, 나머지는 화면 오류 줄로.
        if (!(e instanceof AppError && e.params.field)) return onError(e);
        setCheck((prev) => ({ ...(prev ?? NO_CHECK), errors: { ...prev?.errors, [e.params.field]: errorText(e) } }));
      })
      .finally(() => mark(false));
  };

  return (
    <div className={styles.form}>
      <TextInput field="name" testId="pname" s={s} />
      <ResolutionFields s={s} />
      <OutputFields s={s} example={c.example} />
      <BrandKit
        brand={draft.preset.brand}
        errors={s.errors}
        update={(f) => setDraft((d) => d && { ...d, preset: { ...d.preset, brand: { ...d.preset.brand, ...f(d.preset.brand) } } })}
        onError={onError}
      />
      <SafeFields s={s} />
      <Preview {...previewOf(draft)} />
      {other.length > 0 && (
        <ul className={styles.errors} role="alert">
          {other.map(([f, text]) => (
            <li key={f}>{text}</li>
          ))}
        </ul>
      )}
      {c.warnings.length > 0 && (
        <ul className={styles.warnings} data-testid="warnings">
          {c.warnings.map((text) => (
            <li key={text}>{text}</li>
          ))}
        </ul>
      )}
      <div className={styles.foot}>
        <button type="button" className={styles.save} data-testid="save" disabled={saving || invalid || disabled} onClick={save}>
          {format("L_SAVE")}
        </button>
      </div>
    </div>
  );
}
