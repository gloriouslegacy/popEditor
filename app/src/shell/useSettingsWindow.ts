import { useState } from "react";

/** 설정 창 열림과 열 때 보일 절(undefined = 설정 창 기본 AI). 절 없이 열면 기본 절로 되돌린다(F15). */
export function useSettingsWindow() {
  const [open, setOpen] = useState(false);
  const [section, setSection] = useState<"skills">();
  const openSettings = (to?: "skills") => {
    setSection(to);
    setOpen(true);
  };
  return { open, section, openSettings, close: () => setOpen(false) };
}
