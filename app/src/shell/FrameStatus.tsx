import { SaveStatus } from "../features/editor";
import { ConnBadge, UsageStatus } from "../features/settings";
import { format } from "../ui/messages";
import { StatusBar } from "./StatusBar";

interface Props {
  updateFailed: boolean;
  version: string;
  onBadgeClick: () => void;
}

/** 앱 창 상태줄 조립: 왼쪽 저장·업데이트 실패, 오른쪽 사용량·AI 배지·버전. */
export function FrameStatus({ updateFailed, version, onBadgeClick }: Props) {
  return (
    <StatusBar
      left={
        <>
          <SaveStatus />
          {updateFailed && <span>{format("I_UPDATE_CHECK_FAILED")}</span>}
        </>
      }
      version={version}
      usage={<UsageStatus />}
      connBadge={<ConnBadge onClick={onBadgeClick} />}
    />
  );
}
