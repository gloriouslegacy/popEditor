import { useEffect, useState } from "react";
import { DesignView, useFontDeps, useLayouts, type FontSource, type LayoutDeps } from "../../canvas";
import type { Design } from "../../domain";
import { AppError, asAppError, assetUrl, fonts, log, projects, type Opened } from "../../ipc";

/** 썸네일 폰트 의존. 목록 실패 중 AppError 가 아닌 값(버그)만 E_IPC 로 한 줄(D6-1). */
const fontSource: FontSource = {
  list: () => fonts.list().catch((e) => Promise.reject(asAppError(e, "fonts_list", "projects"))),
  layout: fonts.layout,
  assetUrl,
};

/** 화면 단위 썸네일 레이아웃 의존(폰트 목록 한 번). 목록을 받기 전에는 null. */
export const useThumbDeps = (): LayoutDeps | null => useFontDeps(fontSource);

// 카드마다 여는 호출이 몰리지 않게 앱 전체에서 하나씩 차례로. 차례가 오기 전에 화면을 떠난 카드는 열지 않는다.
// shortcut: 보이는 카드만 고르지 않고 목록 순서대로, 프로젝트 50개 넘어 목록이 느리면 보이는 카드만·PNG 썸네일 캐시로.
let queue: Promise<unknown> = Promise.resolve();
function openInTurn(id: string, live: () => boolean): Promise<Opened | null> {
  const turn = queue.then(() => (live() ? projects.open(id) : null));
  // 실패는 turn 을 받은 쪽이 처리한다. 차례 사슬만 다음으로 넘긴다.
  queue = turn.then(
    () => undefined,
    () => undefined,
  );
  return turn;
}

/** projects.open 의 시안. 여는 중·실패·없음(null)은 null, 화면을 떠난 뒤 온 응답은 버린다. */
function useOpenedDesign(id: string): Design | null {
  const [state, setState] = useState<{ id: string; design: Design } | null>(null);
  useEffect(() => {
    let live = true;
    openInTurn(id, () => live).then(
      (opened) => {
        if (live && opened) setState({ id, design: opened.design });
      },
      // AppError 는 백엔드·ipc 가 이미 남겼다(D6-1). 썸네일은 회색 자리 그대로.
      (e: unknown) => asAppError(e, "projects_open", "projects"),
    );
    return () => {
      live = false;
    };
  }, [id]);
  return state?.id === id ? state.design : null;
}

type Props = {
  id: string;
  /** 접근성 이름(감싸는 쪽이 aria-hidden 이면 읽히지 않음). */
  label: string;
  /** `useThumbDeps()` 결과. null 이면 아직 그리지 않는다. */
  deps: LayoutDeps | null;
};

/** 프로젝트 시안 썸네일. 감싸는 상자(회색 자리)를 채우고, 열기 전·실패·폰트 목록 전에는 아무것도 그리지 않는다. */
export function ProjectThumb({ id, label, deps }: Props) {
  const design = useOpenedDesign(id);
  if (!design || !deps) return null;
  return <Drawn id={id} label={label} design={design} deps={deps} />;
}

function Drawn({ id, label, design, deps }: Props & { design: Design; deps: LayoutDeps }) {
  const { layouts, error } = useLayouts(design, deps);
  // AppError 는 이미 남겨졌다. 글꼴 로드 실패처럼 그 밖의 값만 여기서 한 줄, 글자 없이 그린다.
  useEffect(() => {
    if (error && !(error instanceof AppError)) log.warn(`projects thumb E_FONT_LOAD id=${id}`);
  }, [error, id]);
  return <DesignView design={design} layouts={layouts} urlOf={(key) => assetUrl(`project/${id}`, key)} label={label} />;
}
