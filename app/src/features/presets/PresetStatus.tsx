import { formatTime } from "../../ui/format";
import { format, useLanguage } from "../../ui/messages";
import { StatusSlot } from "../../ui/statusSlot";

/** 상태줄 왼쪽(F28): 프리셋 개수, 저장에 성공했으면 그 시각까지. 시각은 Date 로 받아 그릴 때 화면 언어로 맞춘다. */
export function PresetStatus({ count, savedAt }: { count: number; savedAt: Date | null }) {
  useLanguage();
  const text = savedAt ? format("I_PRESETS_SAVED_AT", { n: count, time: formatTime(savedAt) }) : format("L_PRESETS_COUNT", { n: count });
  return (
    <StatusSlot side="left">
      <span>{text}</span>
    </StatusSlot>
  );
}
