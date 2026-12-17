/** 팝업과 트리거·창 가장자리 사이(px, --space-1·--space-2 와 같은 값). */
const GAP = 4;
const EDGE = 8;
/** 팝업 높이 상한: 448px 와 창 높이 60% 중 작은 쪽. */
const MAX_HEIGHT = 448;

type Anchor = { left: number; top: number; bottom: number };
type View = { width: number; height: number };

/**
 * 창 기준(fixed) 팝업 자리. 스크롤 칸 안에서 열려도 칸을 넓히거나 밀지 않게 창에 맞춘다.
 * 왼쪽은 트리거 왼쪽에 맞추되 창 밖이면 안으로 당기고, 아래 자리가 상한보다 모자라고 위가 더 넓으면 위로 연다.
 */
export function popPlace(anchor: Anchor, width: number, view: View) {
  const left = Math.max(EDGE, Math.min(anchor.left, view.width - EDGE - width));
  const cap = Math.min(MAX_HEIGHT, view.height * 0.6);
  const below = view.height - anchor.bottom - GAP - EDGE;
  const above = anchor.top - GAP - EDGE;
  const down = below >= cap || below >= above;
  return {
    left: `${left}px`,
    top: down ? `${anchor.bottom + GAP}px` : "auto",
    bottom: down ? "auto" : `${view.height - anchor.top + GAP}px`,
    maxHeight: `${Math.min(cap, down ? below : above)}px`,
  };
}
