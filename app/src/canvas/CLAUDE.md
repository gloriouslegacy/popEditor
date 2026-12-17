# app/src/canvas — 시안 그리기 (F5 카드·F8 편집기·F10 썸네일)
역할: 시안 + 레이아웃 결과 → SVG 그리기(render.md R1)와 레이아웃 메모·폰트 등록(R5). 그리기·캐시 규칙이 바뀔 때 수정된다
설계: docs/design/render.md R1·R5 · docs/design/design-format.md · docs/nav-drafts/s4-structure.md(H23·H24) · s8-structure.md(C1 폰트 다시 읽기, F20) · docs/design/ui.md

공개 진입점: `index.ts` — `DesignView({design, layouts, urlOf, label, placeholders?})`, `type Layouts`(텍스트 요소 id → 레이아웃), `useLayouts(design, {fetch, fontUrlOf, fontVersion})` → `{layouts, error}`, `useFontDeps(source)`(+ `reload()`)·`FontSource`(폰트 목록·layout·주소를 받아 `LayoutDeps`), `LayoutDeps`·`LayoutFetch`·`LayoutInput`·`FontUrlOf`, 레이아웃 타입 5개(domain 재수출)

의존
- 들어오는 것: features(생성 결과 카드·템플릿 갤러리·편집기 Stage·프로젝트 썸네일·출력 미리보기)
- 나가는 것: domain(생성 타입·레이아웃 타입·limits)·react
- 금지(eslint 가 막음): ipc·features·shell·`@tauri-apps/*`·`../prototype/`. 레이아웃 호출(`fetch` = ipc fonts.layout)·이미지/폰트 주소는 바깥이 인자로 넘긴다

| 파일 | 역할 |
|---|---|
| svg.ts | 요소 → SVG 속성 순수 함수(transformOf·imageAttrs·shapeNode·textLines) |
| DesignView.tsx | svg.ts 결과를 JSX 로 옮기기만(예외: 빈 이미지 자리 rect). viewBox = 캔버스 크기, 요소마다 `<g data-el={id}>` |
| layoutMemo.ts | 앱 전체 메모 하나: 키 (text·family·weight·size·lineHeight·align·width=el.w), LRU 500, 없는 키만 elementsMax 개씩 묶어 호출, fontVersion 바뀌면 비움·대기 중 바뀐 결과 버림. 결과를 계산한 design·fontVersion 이 지금과 다르면 빈 결과 |
| fontDeps.ts | `useFontDeps(source)` — 폰트 목록 전엔 null, 생성·편집기·프로젝트·홈·출력 공용. `reload()`(PC 폰트 복사·업로드 뒤 목록 다시 읽기 — 실패하면 앞 목록 유지, 겹치면 마지막 호출만 반영, 끝나면 fontVersion 올림) |
| fontFaces.ts | 런이 쓰는 패밀리·굵기마다 FontFace 한 번 load → `document.fonts.add`, 실패는 다음 호출 때 재시도 |
| index.ts | 재수출 |

규칙
- 브라우저 줄바꿈을 쓰지 않는다: 줄마다 `<text xml:space=preserve>`, 런마다 `<tspan>`, 줄 범위는 레이아웃의 UTF-8 바이트 범위
- 부르는 쪽: design 참조를 고정해서 넘긴다. fetch·fontUrlOf 는 바뀌어도 다시 계산하지 않음 — 폰트 변화는 fontVersion 으로. `fontUrlOf` 는 대체 폰트(Pretendard·Noto Sans KR) 주소도 돌려줘야 한다
- 실패 시 layouts 는 비우고 error 만(로그·문구는 features)
- 이미지 fit: cover → slice, contain → meet, fill → none. 회전은 `rotate(r cx cy)`
- 빈 이미지 자리(src:null)는 기본으로 그리지 않음. `placeholders` 면 요소 상자 크기의 회색 반투명 rect(템플릿 썸네일)

테스트: `npm test -- canvas` — 그리기(줄·글꼴·회전·fit·도형·자리 표시·lint 차단)·메모(같은 키 재호출 없음·LRU·버전 비움·옛 결과 안 나옴·렌더 루프 없음)·fontDeps(reload 실패 유지·마지막 호출 반영)
