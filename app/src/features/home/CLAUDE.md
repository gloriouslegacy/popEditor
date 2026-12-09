# app/src/features/home — 홈 화면 (F1 첫 화면 · F10 최근 프로젝트)
역할: 첫 화면 안내(새 시안 만들기·단계 바로가기)와 최근 프로젝트 3개(썸네일 포함). 홈 구성·최근 목록 규칙이 바뀔 때 수정된다
설계: docs/spec/popeditor.md 공통 "홈"·F10 · docs/design/ui.md · 모양 참고 prototype/index.html(손으로 다시 씀, import·복사 금지)

공개 진입점: `index.ts` — `HomeScreen`(shell screens 가 씀)

의존
- 나가는 것: ipc(projects.list·open, asAppError)·projects(index: ProjectThumb·useThumbDeps)·ui(Icon·messages·nav·format)·domain(ProjectMeta)
- 들어오는 것: shell
- 금지: `@tauri-apps/*` 직접, 다른 feature 내부 파일, shell, prototype

| 파일 | 역할 |
|---|---|
| HomeScreen.tsx | 새 시안 만들기 → navigate("generate"), 단계 바로가기, RecentProjects 배치 |
| RecentProjects.tsx | projects.list 에서 손상 제외 최근 3개(ProjectThumb 썸네일), 0개 안내, 시각은 ui `formatDateTime`. 누르면 projects.open 으로 먼저 확인 → 성공 navigate("editor", id) / 손상·없음은 홈에 머물며 E_FILE_BROKEN(이름 포함). 화면을 떠난 뒤 늦은 응답 무시. 오류는 `asAppError(e, "projects")` |
| Home.module.css | 화면 스타일 |

규칙
- 문구는 `ui/messages` 카탈로그, 오류는 `formatError`. 정렬은 백엔드 순서 그대로
- 브라우저로 `localhost:1420` 을 열면 백엔드가 없어 E_IPC — 화면 확인은 Tauri 창 또는 ipc 모의 하네스로

테스트: `npm test -- features/home` (Vitest, ipc 모의)
