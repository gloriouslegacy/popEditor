import { useEffect, useRef, useState, type RefObject } from "react";
import { SaveStatus } from "../features/editor";
import { ConnBadge, SettingsWindow, UsageStatus, loadAiOverview, useAiOverview } from "../features/settings";
import { app, smoke, update } from "../ipc";
import { format, useLanguage } from "../ui/messages";
import { NoProject } from "../ui/NoProject";
import { SCREENS, type ScreenId } from "./screens";
import { StatusBar } from "./StatusBar";
import { TopNav } from "./TopNav";
import { UpdateBar } from "./UpdateBar";
import { useGeneralAttrs } from "./useGeneralAttrs";
import styles from "./AppFrame.module.css";

type UpdateCheck = update.UpdateCheck;

/** R8 표식 `update` 값. */
function toSmokeUpdate(result: UpdateCheck): smoke.SmokeUpdate {
  return result.status === "available" ? `available:${result.version}` : result.status;
}

/**
 * 창 끌어 놓기는 웹뷰가 받는다(tauri.conf dragDropEnabled:false). 놓을 칸 밖에 놓은 파일로 웹뷰가 이동해
 * 앱 화면이 사라지지 않게 기본 동작만 취소한다. 칸의 처리(React)는 버블 끝인 window 보다 먼저 돈다.
 */
function useCancelWindowDrop() {
  useEffect(() => {
    // 파일 끌기만. 텍스트 끌어 옮기기·놓기는 기본 동작 그대로.
    const cancel = (e: DragEvent) => {
      if (e.dataTransfer?.types.includes("Files")) e.preventDefault();
    };
    window.addEventListener("dragover", cancel);
    window.addEventListener("drop", cancel);
    return () => {
      window.removeEventListener("dragover", cancel);
      window.removeEventListener("drop", cancel);
    };
  }, []);
}

/**
 * 시작 때 업데이트 확인(F1·R4): settings_get 응답을 받은 뒤 자동 확인(general.autoUpdate) 켬일 때만 1회.
 * 받기에 실패하면 기본 켬으로 보고 확인한다. 건너뛰면 smoke.ready 의 update 는 none.
 */
function useStartupUpdate(screenRef: RefObject<ScreenId>) {
  const { overview, error } = useAiOverview();
  const [updateCheck, setUpdateCheck] = useState<UpdateCheck | null>(null);
  // StrictMode 개발 실행의 effect 두 번 실행에도 확인·smoke_ready 는 1회만.
  const checked = useRef(false);

  useEffect(() => {
    if (checked.current || (!overview && !error)) return;
    checked.current = true;
    const auto = overview?.general.autoUpdate ?? true;
    // ipc 실패(E_IPC 등)도 확인 실패와 같이 상태줄 문구로 보인다(R4: 작업 계속).
    const result = auto
      ? update.check().catch((): UpdateCheck => ({ status: "failed" }))
      : Promise.resolve<UpdateCheck>({ status: "none" });
    result
      .then((r) => {
        // 그사이 정보 절 `지금 확인` 이 찾은 새 버전은 덮지 않는다.
        setUpdateCheck((prev) => prev ?? r);
        // 스모크 표식 실패는 화면을 막지 않는다(ipc call 이 로그를 남김).
        return smoke.ready({ screen: screenRef.current, update: toSmokeUpdate(r) });
      })
      .catch(() => undefined);
  }, [overview, error, screenRef]);

  return [updateCheck, setUpdateCheck] as const;
}

/** 앱 창 껍데기(명세 공통 "앱 창"): 탭 줄·알림줄·현재 화면·상태줄. */
export function AppFrame() {
  useCancelWindowDrop();
  useGeneralAttrs();
  // 언어가 바뀌면 껍데기부터 다시 그려 렌더 때 format 을 부르는 탭 줄·화면·설정 창 글이 함께 바뀐다(F14).
  useLanguage();
  const [screen, setScreen] = useState<ScreenId>("home");
  const [projectId, setProjectId] = useState<string>();
  const [version, setVersion] = useState("");
  const [settingsOpen, setSettingsOpen] = useState(false);
  // 열 때 보일 절. undefined = 설정 창 기본(AI).
  const [settingsSection, setSettingsSection] = useState<"skills">();
  // 지금 확인으로 찾을 때마다 알림줄을 새로 그려 "나중에" 로 숨긴 것도 다시 보인다.
  const [noticeKey, setNoticeKey] = useState(0);
  // smoke.ready 가 확인이 끝난 시점의 화면을 보내도록 state 와 함께 갱신한다.
  const screenRef = useRef<ScreenId>("home");
  const [updateCheck, setUpdateCheck] = useStartupUpdate(screenRef);
  const started = useRef(false);

  useEffect(() => {
    if (started.current) return;
    started.current = true;
    // AI 제공자 상태(F2). 실패는 aiStore 가 error 로 들고 배지는 확인 중으로 남는다.
    void loadAiOverview();
    // 실패는 ipc call 이 이미 로그로 남겼다. 버전 칸만 비우고 화면은 계속.
    app.version().then(
      (v) => setVersion(`v${v}`),
      () => setVersion(""),
    );
  }, []);

  const openSettings = (section?: "skills") => {
    setSettingsSection(section);
    setSettingsOpen(true);
  };
  const navigate = (to: ScreenId, openId?: string) => {
    // 설정은 화면 전환이 아니라 모달(명세 F2·목업 #navSettings). 등록표 항목은 탭 줄 버튼 자리로만 쓴다.
    if (to === "settings") {
      openSettings();
      return;
    }
    if (openId) setProjectId(openId);
    screenRef.current = to;
    setScreen(to);
  };
  const current = SCREENS.find((s) => s.id === screen)!;
  const Screen = current.needsProject && !projectId ? NoProject : current.component;

  return (
    <div className={styles.frame}>
      <div className={styles.nav}>
        <TopNav current={screen} onSelect={navigate} />
      </div>
      <div className={styles.notice}>
        {updateCheck?.status === "available" && <UpdateBar key={noticeKey} version={updateCheck.version} />}
      </div>
      <main className={styles.main}>
        <Screen title={current.label} projectId={projectId} navigate={navigate} openSettings={openSettings} />
      </main>
      <div className={styles.status}>
        <StatusBar
          left={
            <>
              <SaveStatus />
              {updateCheck?.status === "failed" && <span>{format("I_UPDATE_CHECK_FAILED")}</span>}
            </>
          }
          version={version}
          usage={<UsageStatus />}
          connBadge={<ConnBadge onClick={() => openSettings()} />}
        />
      </div>
      <SettingsWindow
        open={settingsOpen}
        section={settingsSection}
        onClose={() => setSettingsOpen(false)}
        onUpdateFound={(info) => {
          setUpdateCheck(info);
          setNoticeKey((k) => k + 1);
        }}
      />
    </div>
  );
}
