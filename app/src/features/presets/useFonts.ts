import { useCallback, useEffect, useRef, useState } from "react";
import { fonts } from "../../ipc";
import { errorText } from "./presetDraft";

/** 폰트 목록(fonts.list) 한 벌. `families` null = 읽는 중. reload 는 늦게 온 이전 응답을 버린다(요청 순번). */
export function useFonts() {
  const [families, setFamilies] = useState<fonts.FontFamily[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const seq = useRef(0);
  const reload = useCallback(() => {
    const n = ++seq.current;
    fonts.list().then(
      (f) => {
        if (n !== seq.current) return;
        setFamilies(f);
        setError(null);
      },
      (e) => n === seq.current && setError(errorText(e)),
    );
  }, []);
  useEffect(reload, [reload]);
  return { families, error, reload };
}
