import { useEffect } from "react";
import { useGeneral } from "../features/settings";
import type { settings } from "../ipc";
import { setLanguage, type Language } from "../ui/messages";

const OS_DARK = "(prefers-color-scheme: dark)";

/** 설정 언어 → 화면 언어(F14). system 은 OS 언어 태그를 Rust `error::Lang::from_tag` 와 같은 규칙으로(앞이 `ko` 면 ko, 그 밖·빈 값은 en). */
export function pickLanguage(setting: settings.General["language"], osTag: string): Language {
  if (setting !== "system") return setting;
  return osTag.startsWith("ko") ? "ko" : "en";
}

/**
 * 일반 항목을 `<html>` 의 `data-theme`(dark·light)·`data-chat-font`(small·medium·large)·`lang` 과 화면 언어로 단다. 값은 ui/tokens.css 가 쓴다.
 * 테마 `system` 은 OS 밝기를 구독해 바뀌면 바로 따라간다. 값을 받기 전에는 백엔드 기본값(system·medium·system).
 */
export function useGeneralAttrs(): void {
  const general = useGeneral();
  const theme = general?.theme ?? "system";
  const chatFont = general?.chatFont ?? "medium";
  const language = pickLanguage(general?.language ?? "system", navigator.language);

  useEffect(() => {
    document.documentElement.lang = language;
    setLanguage(language);
  }, [language]);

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
