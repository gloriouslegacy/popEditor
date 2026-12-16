import { useEffect, useRef, useState } from "react";
import { asAppError, exporter, log, type AppError, type PrintImage } from "../../ipc";

export type PrintMode = "fit" | "actual";

/** CSS mm 가 종이에 ×1.0667 로 찍혀 되돌리는 배율(docs/nav-drafts/s6-precheck.md P0a, Linux WebKitGTK 실측). */
// shortcut: Windows WebView2 배율은 미실측이라 모든 OS 에 Linux 값을 쓴다, 단계 7 Windows 실측 때 OS 별로 나눔
export const PRINT_MM_SCALE = 0.9375;

/** 같은 시안이면 키가 같아 img 가 다시 load 되지 않으므로 인쇄마다 n 을 올려 다시 그린다. */
type PrintJob = PrintImage & { n: number };

/**
 * 인쇄 흐름(F9): printImage → 인쇄 전용 영역에 그림 → load 뒤 window.print().
 * 한 번에 하나, 화면을 떠난 뒤 온 응답은 버린다. 실패는 printImage 거부만 화면에 보인다.
 */
export function usePrint(projectId: string) {
  const [mode, setMode] = useState<PrintMode>("fit");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<AppError | null>(null);
  const [job, setJob] = useState<PrintJob | null>(null);
  const busyRef = useRef(false);
  const live = useRef(true);
  const n = useRef(0);

  useEffect(() => {
    live.current = true;
    return () => {
      live.current = false;
    };
  }, []);

  const end = () => {
    busyRef.current = false;
    setBusy(false);
  };
  const start = () => {
    if (busyRef.current) return;
    busyRef.current = true;
    setBusy(true);
    setError(null);
    exporter.printImage(projectId).then(
      (img) => {
        if (!live.current) return;
        if (img) setJob({ ...img, n: (n.current += 1) });
        else end();
      },
      (e: unknown) => {
        const err = asAppError(e, "export_print_image", "export");
        if (!live.current) return;
        end();
        setError(err);
      },
    );
  };
  // 인쇄 창이 닫힐 때까지 print 가 멈춘다. 취소·프린터 없음도 예외 없이 돌아오므로 조용히 끝낸다(P0a).
  const loaded = () => {
    try {
      window.print();
    } finally {
      end();
    }
  };
  const broken = () => {
    log.warn("export print image load failed");
    end();
  };
  return { mode, setMode, busy, error, job, start, loaded, broken };
}

export type Print = ReturnType<typeof usePrint>;
