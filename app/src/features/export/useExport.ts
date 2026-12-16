import { useEffect, useRef, useState, type RefObject } from "react";
import type { DesignWarning, OutputFormat } from "../../domain";
import { asAppError, exporter, type AppError, type ExportDone, type ExportFolder, type ExportPrep } from "../../ipc";
import { activeFormats, draftOf, fieldError, pdfMinDpi, type ExportDraft, type NumField } from "./exportRules";

type Action = "pick" | "run" | "open";

/** 동작별 실패(폴더 고르기는 폴더 줄, 나머지는 내보내기 버튼 근처). */
export type Failed = { at: Action; error: AppError };

const WARN_KEYS: Record<DesignWarning["kind"], string> = { requiredMissing: "L_WARN_REQUIRED", safeMargin: "L_WARN_SAFE_MARGIN" };

/** 확인창 경고: 생성 카드 배지 3종과 같게 종류마다 한 줄(시안 경고 2종 + 미리보기 레이아웃의 대체 폰트). */
const warnCodes = (ws: DesignWarning[], fallback: boolean) =>
  [...new Set(ws.map((w) => WARN_KEYS[w.kind])), ...(fallback ? ["L_WARN_FALLBACK"] : [])].map((code) => ({ code }));

/** 부른 때와 화면이 같을 때(gen 이 그대로)만 결과를 반영한다. E_IPC 로그는 버린 응답이어도 남긴다(D6-1). */
function settle<T>(gen: RefObject<number>, p: Promise<T>, cmd: string, ok: (v: T) => void, fail: (e: AppError) => void) {
  const token = gen.current;
  p.then(
    (v) => {
      if (token === gen.current) ok(v);
    },
    (e: unknown) => {
      const error = asAppError(e, cmd, "export");
      if (token === gen.current) fail(error);
    },
  );
}

/** 동작은 한 번에 하나(도는 중엔 버튼만 끄고 취소 없음). 실패는 어느 동작인지와 함께. */
function useActions(gen: RefObject<number>) {
  const [busy, setBusy] = useState<Action | null>(null);
  const [failed, setFailed] = useState<Failed | null>(null);
  const busyRef = useRef(false);
  const act = <T>(at: Action, call: () => Promise<T>, cmd: string, ok: (v: T) => void) => {
    if (busyRef.current) return;
    busyRef.current = true;
    setBusy(at);
    setFailed(null);
    const end = () => {
      busyRef.current = false;
      setBusy(null);
    };
    const onOk = (v: T) => {
      end();
      ok(v);
    };
    settle(gen, call(), cmd, onOk, (error) => {
      end();
      setFailed({ at, error });
    });
  };
  return { busy, failed, act };
}

/** 지금 값으로 보낼 형식(막힌 PDF·.ai 뺌)과 내보낼 수 있는지(형식 1개 이상·칸 범위 안). */
function planOf(prep: ExportPrep | null | undefined, draft: ExportDraft) {
  const jpgOn = draft.formats.includes("jpg");
  const dpiBad = fieldError("dpi", draft.dpi) !== null;
  const minDpi = prep && !dpiBad ? pdfMinDpi(prep.w, prep.h, Number(draft.dpi)) : null;
  const formats = activeFormats(draft.formats, minDpi);
  const ready = formats.length > 0 && !dpiBad && !(jpgOn && fieldError("jpgQuality", draft.jpgQuality));
  return { jpgOn, minDpi, formats, ready };
}

/**
 * 출력 화면 흐름(F9): prepare → 초기값, 폴더 고르기·열기, 내보내기(시안 경고가 있으면 확인창 뒤).
 * 화면을 떠난 뒤 온 응답은 버린다.
 */
export function useExport(projectId: string) {
  const [prep, setPrep] = useState<ExportPrep | null | undefined>(undefined);
  const [loadError, setLoadError] = useState<AppError | null>(null);
  const [draft, setDraft] = useState<ExportDraft>({ formats: [], dpi: "", jpgQuality: "" });
  const [folder, setFolder] = useState<ExportFolder | null>(null);
  const [done, setDone] = useState<ExportDone | null>(null);
  const [confirming, setConfirming] = useState(false);
  // 미리보기 레이아웃의 대체 폰트 여부. null = 아직 모름(그동안 내보내기 끔).
  const [fallback, setFallback] = useState<boolean | null>(null);
  const gen = useRef(0);
  const { busy, failed, act } = useActions(gen);

  useEffect(() => {
    gen.current += 1;
    const onPrep = (p: ExportPrep | null) => {
      setPrep(p);
      if (!p) return;
      setDraft(draftOf(p));
      setFolder(p.folder);
    };
    settle(gen, exporter.prepare(projectId), "export_prepare", onPrep, setLoadError);
    return () => {
      gen.current += 1;
    };
  }, [projectId]);

  const { jpgOn, minDpi, formats, ready } = planOf(prep, draft);
  const warnings = warnCodes(done?.designWarnings ?? prep?.warnings ?? [], fallback === true);
  const go = () => {
    setConfirming(false);
    if (!prep) return;
    // JPG 를 안 고르면 품질 칸은 꺼져 있어 프리셋 값을 보낸다(백엔드가 범위를 늘 검사).
    const quality = jpgOn ? Number(draft.jpgQuality) : prep.jpgQuality;
    act("run", () => exporter.run(projectId, formats, Number(draft.dpi), quality), "export_run", (d) => (d ? setDone(d) : setPrep(null)));
  };

  return {
    prep, loadError, draft, folder, busy, done, failed, confirming, warnings, minDpi, jpgOn,
    canRun: ready && busy === null && fallback !== null,
    setFallback,
    setFormats: (next: OutputFormat[]) => setDraft((d) => ({ ...d, formats: next })),
    setField: (field: NumField, text: string) => setDraft((d) => ({ ...d, [field]: text })),
    request: () => (warnings.length > 0 ? setConfirming(true) : go()),
    go,
    cancel: () => setConfirming(false),
    pick: () => act("pick", exporter.pickFolder, "export_pick_folder", (f) => f && setFolder(f)),
    open: () => act("open", exporter.openFolder, "export_open_folder", () => undefined),
  };
}
