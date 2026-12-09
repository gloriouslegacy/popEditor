import { useEffect, useState } from "react";
import { AppError, assetUrl, fonts, log, type AssetArea } from "../../ipc";
import { format } from "../../ui/messages";
import { errorText } from "./presetDraft";
import form from "./PresetForm.module.css";
import brand from "./BrandKit.module.css";
import styles from "./FontList.module.css";

type Family = fonts.FontFamily;
type Target = { family: string; weight: number };

interface Props {
  /** useFonts 의 목록(FontFields 와 같은 한 벌). null = 읽는 중. */
  families: Family[] | null;
  /** 업로드·삭제가 끝나면 부른다(제목·본문 폰트 선택 목록도 함께 갱신). */
  reload: () => void;
  onError: (e: unknown) => void;
}

/** 미리보기 전용 face 이름 — 앱 화면 글꼴과 섞이지 않게 접두어를 붙인다. */
const faceName = (family: string) => `popfont ${family}`;
const registered = new Set<string>();

/** 행 미리보기용 @font-face 를 FontFace API 로 등록(asset 마다 한 번). 실패해도 목록은 그대로 보인다. */
function registerFaces(families: Family[]) {
  const failed: string[] = [];
  for (const f of families) {
    for (const { weight, asset } of f.files) {
      if (registered.has(asset)) continue;
      const i = asset.indexOf("/");
      try {
        const url = assetUrl(asset.slice(0, i) as AssetArea, asset.slice(i + 1));
        document.fonts.add(new FontFace(faceName(f.family), `url(${url})`, { weight: String(weight) }));
        registered.add(asset);
      } catch {
        failed.push(asset);
      }
    }
  }
  // 목록은 그대로 보이니 자동 복구 WARN. 자산 키(파일 이름)는 로그에 넣지 않는다(D6-1).
  if (failed.length) log.warn(`font preview skipped count=${failed.length}`);
}

/** 비동기 버튼 한 벌: 진행 중 잠금·AppError 는 그 구획 문구로, 그 밖은 onError. */
function useAction(onError: (e: unknown) => void) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const run = <T,>(p: () => Promise<T>, done: (r: T) => void) => {
    setBusy(true);
    setError(null);
    p()
      .then(done)
      .catch((e) => (e instanceof AppError ? setError(errorText(e)) : onError(e)))
      .finally(() => setBusy(false));
  };
  return { busy, error, run };
}

const Confirm = ({ text, yes, busy, testId, onYes, onNo }: { text: string; yes: string; busy: boolean; testId: string; onYes: () => void; onNo: () => void }) => (
  <div className={styles.ask} data-testid={testId}>
    <span>{text}</span>
    <button type="button" data-testid={`${testId}Yes`} disabled={busy} onClick={onYes}>
      {yes}
    </button>
    <button type="button" data-testid={`${testId}No`} onClick={onNo}>
      {format("L_CANCEL")}
    </button>
  </div>
);

/** #fontList: 패밀리 · 굵기 · 출처(내장/업로드)와 그 폰트로 쓴 미리보기. 업로드 폰트만 굵기별 삭제(인라인 확인). */
function FontRows({ families, reload, onError }: Props) {
  const [target, setTarget] = useState<Target | null>(null);
  const { busy, error, run } = useAction(onError);
  useEffect(() => {
    if (families) registerFaces(families);
  }, [families]);
  const remove = (t: Target) =>
    run(
      () => fonts.remove(t.family, t.weight),
      () => {
        setTarget(null);
        reload();
      },
    );
  return (
    <div className={`${form.field} ${brand.group}`}>
      <span className={form.label}>{format("L_FONT_LIST")}</span>
      <ul className={styles.rows} data-testid="fontList">
        {families?.map((f) => (
          <li key={f.family} className={styles.row} data-testid={`font-${f.family}`}>
            <span className={styles.sample} style={{ fontFamily: JSON.stringify(faceName(f.family)) }}>
              {format("L_FONT_SAMPLE")}
            </span>
            {format("L_FONT_ROW", {
              name: format(f.source === "upload" ? "L_FONT_UPLOADED" : "L_FONT_BUILTIN", { name: f.family }),
              weights: f.weights.join(", "),
            })}
            {f.source === "upload" &&
              f.weights.map((w) => (
                <button
                  type="button"
                  key={w}
                  className={brand.remove}
                  data-testid={`fontDel-${f.family}-${w}`}
                  aria-label={format("L_REMOVE_ITEM", { name: `${f.family} ${w}` })}
                  disabled={busy}
                  onClick={() => setTarget({ family: f.family, weight: w })}
                >
                  {format("L_REMOVE_ITEM", { name: w })}
                </button>
              ))}
          </li>
        ))}
      </ul>
      {target && (
        <Confirm
          testId="fontDel"
          text={format("I_FONT_DEL_CONFIRM", target)}
          yes={format("L_REMOVE")}
          busy={busy}
          onYes={() => remove(target)}
          onNo={() => setTarget(null)}
        />
      )}
      {error && (
        <span className={form.err} data-testid="err-fontList">
          {error}
        </span>
      )}
    </div>
  );
}

/** #fontUpload: TTF/OTF 업로드·라이선스 안내. 같은 패밀리·굵기(conflict)면 인라인 확인 뒤 overwrite 로 다시 보낸다. */
function FontUpload({ reload, onError }: Omit<Props, "families">) {
  const [pending, setPending] = useState<(Target & { file: File }) | null>(null);
  const { busy, error, run } = useAction(onError);
  const send = (file: File, overwrite = false) => {
    setPending(null);
    run(
      () => fonts.upload(file, overwrite),
      (r) => (r.status === "conflict" ? setPending({ file, family: r.family, weight: r.weight }) : reload()),
    );
  };
  return (
    <div className={form.field}>
      <span className={form.label}>{format("L_FONT_UPLOAD_FIELD")}</span>
      <label className={brand.drop} data-testid="fontUpload">
        {format("L_FONT_UPLOAD")}
        <small data-testid="fontLicense">{format("I_FONT_LICENSE")}</small>
        <input
          type="file"
          accept=".ttf,.otf"
          data-testid="fontFile"
          disabled={busy || pending !== null}
          onChange={(e) => {
            const file = e.target.files?.[0];
            e.target.value = "";
            if (file) send(file);
          }}
        />
      </label>
      {pending && (
        <Confirm
          testId="fontOverwrite"
          text={format("I_FONT_OVERWRITE", { family: pending.family, weight: pending.weight })}
          yes={format("L_FONT_OVERWRITE")}
          busy={busy}
          onYes={() => send(pending.file, true)}
          onNo={() => setPending(null)}
        />
      )}
      {error && (
        <span className={form.err} data-testid="err-fontUpload">
          {error}
        </span>
      )}
    </div>
  );
}

/** 폰트 목록·업로드(F11). 목록은 BrandKit 의 useFonts 한 벌을 받는다. */
export const FontList = (props: Props) => (
  <>
    <FontRows {...props} />
    <FontUpload reload={props.reload} onError={props.onError} />
  </>
);
