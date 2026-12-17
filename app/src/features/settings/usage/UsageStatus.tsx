import { useEffect } from "react";
import { settings } from "../../../ipc";
import { UsageBar } from "./UsageBar";
import type { UsageLink } from "./UsagePopup";
import { refreshUsage, startUsage, stopUsage, useUsage } from "./usageStore";

// 실패는 ipc call 이 이미 로그로 남겼다. 화면은 그대로 둔다.
const openLink = (link: UsageLink): void => void settings.openLink(link).catch(() => undefined);

/** 상태줄 사용량 묶음(F13). 붙어 있는 동안 자동 조회를 돌리고, 첫 AI 상태 확인 전에는 아무것도 그리지 않는다. */
export function UsageStatus({ onOpenSettings }: { onOpenSettings?: () => void }) {
  const { prefs, providers, rows, links, refreshing, now } = useUsage();
  useEffect(() => {
    startUsage();
    return stopUsage;
  }, []);
  if (!prefs) return null;
  return (
    <UsageBar
      prefs={prefs}
      providers={providers}
      rows={rows}
      links={links}
      refreshing={refreshing}
      now={now}
      onRefresh={refreshUsage}
      onOpenLink={openLink}
      onOpenSettings={onOpenSettings}
    />
  );
}
