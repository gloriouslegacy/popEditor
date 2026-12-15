import { useEffect } from "react";
import { useGeneral } from "../features/settings";

const OS_DARK = "(prefers-color-scheme: dark)";

/**
 * 일반 항목을 `<html>` 의 `data-theme`(dark·light)·`data-chat-font`(small·medium·large)로 단다. 값은 ui/tokens.css 가 쓴다.
 * 테마 `system` 은 OS 밝기를 구독해 바뀌면 바로 따라간다. 값을 받기 전에는 백엔드 기본값(system·medium).
 */
export function useGeneralAttrs(): void {
  const general = useGeneral();
  const theme = general?.theme ?? "system";
  const chatFont = general?.chatFont ?? "medium";

  useEffect(() => {
    const root = document.documentElement;
    root.dataset.chatFont = chatFont;
    if (theme !== "system") {
      root.dataset.theme = theme;
      return;
    }
    const os = window.matchMedia(OS_DARK);
    const apply = () => {
      root.dataset.theme = os.matches ? "dark" : "light";
    };
    apply();
    os.addEventListener("change", apply);
    return () => os.removeEventListener("change", apply);
  }, [theme, chatFont]);
}
