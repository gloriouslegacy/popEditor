# app/src/canvas — 시안 그리기 (F5 카드·F8 편집기)
역할: 시안 + 레이아웃 결과 → SVG 그리기(render.md R1). 그리기 규칙이 바뀔 때 수정된다
설계: docs/design/render.md R1·R5 · docs/design/design-format.md · docs/nav-drafts/s4-structure.md 69~70행(H23·H24) · docs/design/ui.md

공개 진입점: `index.ts` — `DesignView({design, layouts, urlOf, label})`, `type Layouts`(텍스트 요소 id → 레이아웃), 레이아웃 타입 5개(domain 재수출). H24 에서 레이아웃 메모·폰트 등록이 더해진다

의존
- 들어오는 것: features(생성 결과 카드·템플릿 갤러리·편집기)
- 나가는 것: domain(생성 타입·레이아웃 타입·limits)·react
- 금지(eslint 가 막음): ipc·features·shell·`@tauri-apps/*`·`../prototype/`. 이미지 주소(`urlOf`)와 레이아웃은 바깥이 인자로 넘긴다

| 파일 | 역할 |
|---|---|
| svg.ts | 요소 → SVG 속성 순수 함수(transformOf·imageAttrs·shapeNode·textLines) |
| DesignView.tsx | svg.ts 결과를 JSX 로 옮기기만. viewBox = 캔버스 크기, 요소마다 `<g>` |
| index.ts | 재수출 |

규칙
- 브라우저 줄바꿈을 쓰지 않는다: 줄마다 `<text xml:space=preserve>`, 런마다 `<tspan>`, 줄 범위는 레이아웃의 UTF-8 바이트 범위
- 레이아웃은 요소 폭 `el.w` 를 입력 width 로 계산한 것이어야 한다(줄 x 는 그 기준, 부르는 쪽 책임)
- 이미지 fit: cover → slice, contain → meet, fill → none. 회전은 `rotate(r cx cy)`
- 빈 이미지 자리(src:null)는 지금 그리지 않음(템플릿 갤러리에서 자리 표시 필요 여부는 H26 에서 정함)
- 레이아웃이 아직 없는 텍스트는 그리지 않는다(불러오는 중 처리는 H24)

테스트: `npm test -- canvas` — 줄별 text·글자 크기·런 글꼴·앞 공백·회전·fit 3종·도형 4종·lint 차단
