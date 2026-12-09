# app/src/features/projects — 프로젝트 목록 화면 (F10)
역할: 프로젝트 목록(이름·프리셋 이름·수정 시각·썸네일)·열기·이름 변경·삭제·새 프로젝트(생성 화면으로). 목록·관리 규칙이 바뀔 때 수정된다
설계: docs/spec/popeditor.md F10 · docs/nav-drafts/s4-structure.md H30 행 · docs/design/ui.md · 모양 참고 prototype/projects.html(#projList #newProj #renameDlg #delDlg, 손으로 다시 씀, import·복사 금지)

공개 진입점: `index.ts` — `ProjectsScreen`(shell screens 가 씀) · `ProjectThumb`·`useThumbDeps`(home 이 씀)

의존
- 나가는 것: ipc(projects·presets·fonts·assetUrl)·canvas(DesignView·useFontDeps·useLayouts)·ui·domain
- 들어오는 것: shell·home
- 금지: `@tauri-apps/*` 직접, 다른 feature 내부 파일, prototype

| 파일 | 역할 |
|---|---|
| ProjectsScreen.tsx | 목록 불러오기·정렬은 백엔드 순서 그대로(updatedAt 최신 순, 손상은 맨 뒤), 빈 목록 안내, 새 프로젝트 → navigate("generate"), 열기 → navigate("editor", id) |
| ProjectCard.tsx | 이름·프리셋 이름·수정 시각·썸네일, 손상(meta 없음)은 "열 수 없음"·열기 비활성·삭제만 |
| ProjectThumb.tsx | projects.open 결과를 DesignView 로 그림(한 번에 하나씩 열기, 손상은 아이콘, 늦은 응답 무시) |
| RenameDialog.tsx | 이름 1~60자(limits), E_REQUIRED·E_FILENAME 칸 오류, 저장 안 함 |
| (삭제 확인) | 문구 `프로젝트를 삭제합니다. 내보낸 파일은 지우지 않습니다` |

규칙
- 수치 한계는 domain `limits` 만. 문구는 `ui/messages` 카탈로그, 오류는 `formatError`
- 이름 규칙 검사는 화면 즉시 + 백엔드 최종(F3 프리셋 이름과 같은 규칙)
- 명세 F 에 없는 컨트롤은 목업에 있어도 만들지 않는다

테스트: `npm test -- features/projects` (Vitest, ipc 모의) — T10.3·T10.4·T10.5(화면)·썸네일
