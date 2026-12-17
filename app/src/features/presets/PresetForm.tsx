import { useEffect, useRef, useState, type Dispatch, type KeyboardEvent, type ReactNode, type SetStateAction } from "react";
import type { Preset } from "../../domain";
import { AppError, log, presets } from "../../ipc";
import { Icon } from "../../ui/Icon";
import { format } from "../../ui/messages";
import { ensureCopied, type FontPick } from "../fontPick";
import { BrandKit } from "./BrandKit";
import { useFonts } from "./useFonts";
import { OutputFields, ResolutionFields, SafeFields, TextInput, type Section } from "./FormFields";
import { FORM_FIELDS, checkDraft, errorText, fromValidate, newPreset, previewOf, toDraft, toPreset, type Check, type Draft, type Errors } from "./presetDraft";
import { Preview } from "./Preview";
import styles from "./PresetForm.module.css";
import bar from "./PresetTabs.module.css";

const DEBOUNCE_MS = 300;
const NO_CHECK: Check = { errors: {}, warnings: [], example: null };

type Tab = "res" | "out" | "brand" | "safe";
type TabState = { tab: Tab; setTab: (t: Tab) => void };
/** fields = 그 탭에 칸이 있는 오류 경로. */
const TABS: { id: Tab; label: string; fields: RegExp }[] = [
  { id: "res", label: "L_SECTION_RES", fields: /^(w|h|grid\..+)$/ },
  { id: "out", label: "L_SECTION_OUT", fields: /^(outputs|dpi|fileNamePattern)$/ },
  { id: "brand", label: "L_SECTION_BRAND", fields: /^brand\./ },
  { id: "safe", label: "L_SECTION_SAFE", fields: /^(safeMargin\..+|logoAnchor)$/ },
];

interface Props {
  /** "" = 새 프리셋(기본값). */
  id: string;
  onSaved: (id: string) => void;
  onError: (e: unknown) => void;
  /** 저장 시작 true·끝 false: 화면이 저장 중 목록 조작을 막는다. */
  onSaving: (saving: boolean) => void;
  /** 화면 요청(목록 읽기·복제·삭제) 중이면 저장을 막는다. */
  disabled: boolean;
  /** 저장 버튼(읽는 중이면 null)을 받아 위 막대를 그린다 — 선택 없음 화면과 같은 막대를 쓰려고 화면이 그린다. */
  top: (save: ReactNode) => ReactNode;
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

/** 브랜드 킷의 PC 폰트는 저장하는 이 순간 복사해 복사한 값으로 저장한다(F20). 실패는 그 칸 오류 — file 은 목록 id(hex) 라 패밀리 이름으로. */
async function copyFonts(p: Preset): Promise<Preset> {
  const copy = (field: string, f: FontPick) =>
    ensureCopied(f).catch((e: AppError) => {
      throw new AppError(e.code, e.message, { ...e.params, field, file: f.family }, { cause: e });
    });
  const titleFont = await copy("brand.titleFont", p.brand.titleFont);
  const bodyFont = await copy("brand.bodyFont", p.brand.bodyFont);
  return { ...p, brand: { ...p.brand, titleFont, bodyFont } };
}

/** 탭 줄. 오류가 있는 탭은 경고 아이콘과 설명(title·접근성 이름)으로 알린다: 감춘 탭의 오류도 저장을 막기 때문. */
function Tabs({ tab, setTab, errors }: TabState & { errors: Errors }) {
  const move = (e: KeyboardEvent<HTMLDivElement>) => {
    const step = e.key === "ArrowLeft" ? -1 : e.key === "ArrowRight" ? 1 : 0;
    if (!step) return;
    const i = (TABS.findIndex((t) => t.id === tab) + step + TABS.length) % TABS.length;
    setTab(TABS[i].id);
    (e.currentTarget.children[i] as HTMLElement).focus();
  };
  return (
    <div className={bar.tabs} role="tablist" onKeyDown={move}>
      {TABS.map(({ id, label, fields }) => {
        const bad = Object.keys(errors).filter((f) => fields.test(f));
        // title 만으로는 스크린리더가 안 읽을 수 있어 접근성 이름에도 같은 글을 넣는다.
        const say = bad.length ? [format(label), ...bad.map((f) => errors[f])].join("\n") : undefined;
        return (
          <button
            type="button"
            key={id}
            role="tab"
            id={`preset-tab-${id}`}
            className={bar.tab}
            aria-controls={`preset-${id}`}
            aria-selected={id === tab}
            tabIndex={id === tab ? 0 : -1}
            title={say}
            aria-label={say}
            onClick={() => setTab(id)}
          >
            {format(label)}
            {bad.length > 0 && <Icon name="warning" />}
          </button>
        );
      })}
    </div>
  );
}

interface BodyProps extends TabState {
  draft: Draft;
  setDraft: Dispatch<SetStateAction<Draft | null>>;
  check: Check;
  local: Errors;
  onError: (e: unknown) => void;
  fonts: ReturnType<typeof useFonts>;
}

/** 이름·탭·탭 내용과 칸이 없는 오류·경고. 고르지 않은 탭도 감추기만 해 입력 중 값과 업로드 응답이 남는다. */
function FormBody({ draft, setDraft, check: c, local, onError, fonts, tab, setTab }: BodyProps) {
  const s: Section = {
    draft,
    errors: { ...c.errors, ...local },
    setText: (t) => setDraft({ ...draft, text: { ...draft.text, ...t } }),
    patch: (p) => setDraft({ ...draft, preset: { ...draft.preset, ...p } }),
  };
  const other = Object.entries(c.errors).filter(([f]) => !FORM_FIELDS.has(f));
  const pane = (id: Tab, fields: ReactNode) => (
    <div role="tabpanel" id={`preset-${id}`} aria-labelledby={`preset-tab-${id}`} className={id === tab ? styles.pane : styles.off}>
      {fields}
    </div>
  );
  return (
    <div className={styles.form}>
      <div className={styles.head}>
        <TextInput field="name" testId="pname" s={s} />
      </div>
      <Tabs tab={tab} setTab={setTab} errors={s.errors} />
      <div className={styles.panes}>
        {pane("res", <ResolutionFields s={s} />)}
        {pane("out", <OutputFields s={s} example={c.example} />)}
        {pane(
          "brand",
          <BrandKit
            brand={draft.preset.brand}
            errors={s.errors}
            update={(f) => setDraft((d) => d && { ...d, preset: { ...d.preset, brand: { ...d.preset.brand, ...f(d.preset.brand) } } })}
            onError={onError}
            fonts={fonts}
          />,
        )}
        {pane("safe", <SafeFields s={s} />)}
        <div className={tab === "res" || tab === "safe" ? undefined : styles.off}>
          <Preview {...previewOf(draft)} />
        </div>
      </div>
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
    </div>
  );
}

/** 프리셋 하나의 편집: 즉시 검사·validate 결과·저장. */
function Editor({ id, onSaved, onError, onSaving, disabled, top, tab, setTab }: Props & TabState) {
  const [draft, setDraft] = useDraft(id, onError);
  const local = draft ? checkDraft(draft) : {};
  const invalid = Object.keys(local).length > 0;
  const [check, setCheck] = useCheck(draft, invalid, onError);
  const fonts = useFonts();
  // 저장 중 true: 버튼을 막아 연속 클릭에도 save 를 한 번만 부른다.
  const [saving, setSaving] = useState(false);
  const c = check ?? NO_CHECK;

  const mark = (on: boolean) => {
    setSaving(on);
    onSaving(on);
  };
  const save = (d: Draft) => {
    mark(true);
    const p = toPreset(d);
    copyFonts(p)
      .then((q) => {
        if (q.brand.titleFont !== p.brand.titleFont || q.brand.bodyFont !== p.brand.bodyFont) {
          fonts.reload();
          // 다음 저장이 같은 PC 폰트를 다시 복사하지 않게 폼 값도 복사한 값으로(그사이 고쳤으면 그대로).
          setDraft((x) => (x === d ? { ...d, preset: { ...d.preset, brand: q.brand } } : x));
        }
        return presets.save(q);
      })
      .then((r) => {
        setCheck((prev) => ({ ...(prev ?? NO_CHECK), errors: {}, warnings: r.warnings.map(errorText) }));
        onSaved(r.preset.id);
      })
      .catch((e) => {
        // 칸이 있는 오류(E_DUP_NAME 등)는 그 칸에(감춘 탭이면 그 탭을 연다), 나머지는 화면 오류 줄로.
        if (!(e instanceof AppError && e.params.field)) return onError(e);
        setCheck((prev) => ({ ...(prev ?? NO_CHECK), errors: { ...prev?.errors, [e.params.field]: errorText(e) } }));
        const hit = TABS.find((t) => t.fields.test(e.params.field));
        if (hit) setTab(hit.id);
      })
      .finally(() => mark(false));
  };

  return (
    <>
      {top(
        draft && (
          <button type="button" className={styles.save} data-testid="save" disabled={saving || invalid || disabled} onClick={() => save(draft)}>
            {format(saving ? "L_PRESET_SAVING" : "L_SAVE")}
          </button>
        ),
      )}
      {draft && <FormBody draft={draft} setDraft={setDraft} check={c} local={local} onError={onError} fonts={fonts} tab={tab} setTab={setTab} />}
    </>
  );
}

/** 프리셋 편집 폼(F3). 프리셋이 바뀌면 편집 상태는 새로 만들고 보던 탭은 남긴다. */
export function PresetForm(props: Props) {
  const [tab, setTab] = useState<Tab>("res");
  return <Editor key={props.id} {...props} tab={tab} setTab={setTab} />;
}
