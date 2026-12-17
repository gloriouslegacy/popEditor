import { useCallback, useRef, useState } from "react";
import { asAppError, fonts } from "../../ipc";

/**
 * PC 폰트 목록(F20). `reload` 때마다 다시 읽고, 읽는 동안은 앞 목록을 그대로 둔다.
 * 실패면 list = null(PC 묶음 없이 — 오류창 없음). 백엔드 형태 오류는 백엔드가 남기고 E_IPC 만 asAppError 가 남긴다.
 */
export function usePcFonts() {
  const [list, setList] = useState<fonts.PcFont[] | null>(null);
  const [loading, setLoading] = useState(false);
  // 앞 요청이 늦게 끝나 새 목록을 덮지 않게 마지막 요청만 반영한다.
  const seq = useRef(0);

  const reload = useCallback(() => {
    const n = ++seq.current;
    setLoading(true);
    const done = (next: fonts.PcFont[] | null) => {
      if (n !== seq.current) return;
      setList(next);
      setLoading(false);
    };
    fonts.listPc().then(done, (e: unknown) => {
      asAppError(e, "fonts_list_pc", "fontPick");
      done(null);
    });
  }, []);

  return { list, loading, reload };
}
