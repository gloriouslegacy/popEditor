import { SaveStatus } from "../features/editor";
import { ConnBadge, UsageStatus } from "../features/settings";
import { format } from "../ui/messages";
import { StatusBar } from "./StatusBar";

interface Props {
  updateFailed: boolean;
  version: string;
  onBadgeClick: () => void;
  /** 사용량 팝업 `표시 설정` — 설정 창 사용량 묶음(F26). */
  onUsageSettings: () => void;
}

/** 앱 창 상태줄 조립: 왼쪽 저장·업데이트 실패, 오른쪽 사용량·AI 배지·버전. */
export function FrameStatus({ updateFailed, version, onBadgeClick, onUsageSettings }: Props) {
  return (
    <StatusBar
      left={
        <>
          <SaveStatus />
          {updateFailed && <span>{format("I_UPDATE_CHECK_FAILED")}</span>}
        </>
      }
      version={version}
      usage={<UsageStatus onOpenSettings={onUsageSettings} />}
      connBadge={<ConnBadge onClick={onBadgeClick} />}
    />
  );
}
