import { useEffect, useReducer, useState } from "react";
import { useLayouts, type LayoutDeps, type Layouts } from "../../canvas";
import type { Design } from "../../domain";
import { editorReducer, initEditor, type EditorAction, type EditorState } from "./editorState";
import { fitHeight } from "./fitHeight";
import type { Autosave } from "./useAutosave";

/** reset = 백엔드가 준 새 시안(재적용 결과)으로 처음부터 — 화면 안에서만 쓰는 동작. */
type Action = EditorAction | { type: "reset"; design: Design };
const reduce = (s: EditorState, a: Action) => (a.type === "reset" ? initEditor(a.design) : editorReducer(s, a));

/**
 * 편집 흐름(F8, s5 결정 2·3): reducer + 레이아웃 + 텍스트 넘침 높이 확장 + 자동 저장.
 * design 이 바뀌면(재적용) 그 값으로 다시 시작하고 저장하지 않는다(백엔드가 이미 저장). 시안이 바뀔 때마다(rev) autosave.
 */
export function useEditor(design: Design, deps: LayoutDeps, autosave: Autosave) {
  const [base, setBase] = useState(design);
  const [state, dispatch] = useReducer(reduce, design, initEditor);
  if (base !== design) {
    setBase(design);
    dispatch({ type: "reset", design });
  }
  const { layouts, error } = useLayouts(state.design, deps);

  // 지금 시안의 결과가 오기 전(빈 결과)에는 직전 결과를 보인다 — 드래그·입력 중 글자가 깜빡이지 않게.
  const [shown, setShown] = useState<Layouts>(layouts);
  if (shown !== layouts && (error || Object.keys(layouts).length > 0)) setShown(layouts);

  // 내용 높이 > 상자 h 면 h 를 늘린다(fitHeight). layouts 는 지금 시안의 결과일 때만 비어 있지 않다.
  useEffect(() => {
    for (const el of state.design.elements) {
      const lay = el.kind === "text" ? layouts[el.id] : undefined;
      const h = lay ? fitHeight(el.h, lay.contentHeight) : el.h;
      if (h !== el.h) dispatch({ type: "setProp", id: el.id, value: { field: "h", value: h } });
    }
  }, [layouts, state.design]);

  useEffect(() => {
    if (state.rev > 0) autosave(state.design);
  }, [state.design, state.rev, autosave]);

  return { state, dispatch, layouts: shown, error };
}
