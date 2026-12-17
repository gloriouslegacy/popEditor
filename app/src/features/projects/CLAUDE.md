# app/src/features/projects — 프로젝트 목록 화면 (F10)
역할: 프로젝트 목록(이름·프리셋 이름·수정 시각·썸네일)·열기·이름 바꾸기·삭제·새 프로젝트(생성 화면으로). 목록·관리 규칙이 바뀔 때 수정된다
설계: docs/spec/popeditor.md F10 · v0.2.0 F21(T21.2) · docs/nav-drafts/s4-structure.md H30 행 · docs/design/ui.md · 모양 참고 prototype/v2-projects.html(손으로 다시 씀, import·복사 금지)

공개 진입점: `index.ts` — `ProjectsScreen`(shell screens 가 씀) · `ProjectThumb`·`useThumbDeps`(home 이 씀)

의존
- 나가는 것: ipc(projects·presets·fonts·assetUrl)·canvas(DesignView·useFontDeps·useLayouts)·ui(useMenuButton·Menu.module.css·messages·Icon)·domain
- 들어오는 것: shell·home
- 금지: `@tauri-apps/*` 직접, 다른 feature 내부 파일, prototype

| 파일 | 역할 |
|---|---|
| ProjectsScreen.tsx · Projects.module.css | 고정 위 막대(제목·새 프로젝트)·목록 불러오기(백엔드 순서 그대로 — updatedAt 최신 순, 손상은 맨 뒤)·빈 목록 안내·새 프로젝트 → navigate("generate")·열기 → navigate("editor", id)·삭제 확인(`I_PROJECT_DELETE`·`I_PROJECT_DELETE_KEEP` 키마다 한 문단 — 이어 붙이지 않음) |
| ProjectCard.tsx | 이름·프리셋 이름·수정 시각·썸네일·`⋯` 메뉴(이름 바꾸기·삭제 — useMenuButton), 손상(meta 없음)은 "열 수 없음"·열기 비활성·삭제만 |
| ProjectThumb.tsx | projects.open 결과를 DesignView 로 그림(한 번에 하나씩 열기, 손상은 아이콘, 늦은 응답 무시) |
| RenameDialog.tsx | 이름 1~60자(limits), E_REQUIRED·E_FILENAME 칸 오류, 저장 안 함 |

규칙
- 수치 한계는 domain `limits` 만. 문구는 `ui/messages` 카탈로그(`L_RENAME` = 이름 바꾸기), 오류는 `formatError`. 문구 키를 이어 붙여 문장을 만들지 않는다(어순은 카탈로그 몫)
- 이름 규칙 검사는 화면 즉시 + 백엔드 최종(F3 프리셋 이름과 같은 규칙)
- 명세 F 에 없는 컨트롤은 목업에 있어도 만들지 않는다

테스트: `npm test -- features/projects` (Vitest, ipc 모의) — projects.test(T10.3·T10.4·T10.5 화면)·cardMenu.test(`⋯` 메뉴 키보드·손상 카드·삭제 확인 두 문단)·썸네일
