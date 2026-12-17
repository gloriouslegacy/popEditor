import { useLayoutEffect, useRef, useState } from "react";
import type { Canvas } from "../../domain";

/** 가운데 칸 안쪽 여백 합(CSS .stage padding 24 × 2). */
const STAGE_PAD = 48;

/** 보이는 가운데를 스크롤 폭·높이 비율로(넘치지 않거나 크기 0 이면 0.5). */
const centerOf = (b: HTMLElement) => [
  (b.scrollLeft + b.clientWidth / 2) / b.scrollWidth || 0.5,
  (b.scrollTop + b.clientHeight / 2) / b.scrollHeight || 0.5,
];

/**
 * 가운데 칸 배율(F23): 맞춤이면 칸에 시안 전체가 보이는 배율을 칸 크기가 바뀔 때마다 다시 재고, 손 배율(%)이면 그 값을 유지한다.
 * 화면 메모리라 편집기를 떠났다 오거나 프로젝트를 다시 열면(Workspace 가 새로 그려짐) 맞춤으로 시작한다.
 * ResizeObserver 첫 알림이 그리기 전에 온다. 칸 크기가 0 이면(숨김) 이전 맞춤 값.
 * 배율을 바꾸기 직전 보이는 가운데를 기억했다가, 새 크기로 그린 뒤 그 자리가 가운데에 오게 스크롤한다(범위 끝은 브라우저가 붙임).
 */
export function useZoom({ w, h }: Pick<Canvas, "w" | "h">) {
  const ref = useRef<HTMLDivElement>(null);
  const center = useRef([0.5, 0.5]);
  const [fitScale, setFitScale] = useState(1);
  const [hand, setHand] = useState<number | null>(null);
  useLayoutEffect(() => {
    const box = ref.current!;
    const ro = new ResizeObserver(() => {
      const s = Math.min((box.clientWidth - STAGE_PAD) / w, (box.clientHeight - STAGE_PAD) / h);
      if (s <= 0) return;
      center.current = centerOf(box);
      setFitScale(s);
    });
    ro.observe(box);
    return () => ro.disconnect();
  }, [w, h]);
  const scale = hand === null ? fitScale : hand / 100;
  useLayoutEffect(() => {
    const box = ref.current!;
    const [x, y] = center.current;
    box.scrollLeft = x * box.scrollWidth - box.clientWidth / 2;
    box.scrollTop = y * box.scrollHeight - box.clientHeight / 2;
  }, [scale]);
  const zoomTo = (percent: number | null) => {
    center.current = centerOf(ref.current!);
    setHand(percent);
  };
  return { ref, scale, setPercent: zoomTo, fit: () => zoomTo(null) };
}
