import { useState } from "react";

/**
 * 설정 창 열림과 열 때 보일 절(undefined = 설정 창 기본 AI). 절 없이 열면 기본 절로 되돌린다(F15).
 * "usage" 는 AI 절을 열고 사용량 묶음 제목으로 포커스한다(F26).
 */
export function useSettingsWindow() {
  const [open, setOpen] = useState(false);
  const [to, setTo] = useState<"skills" | "usage">();
  const openSettings = (next?: "skills" | "usage") => {
    setTo(next);
    setOpen(true);
  };
  const usage = to === "usage";
  return { open, section: usage ? ("ai" as const) : to, focus: usage ? to : undefined, openSettings, close: () => setOpen(false) };
}
