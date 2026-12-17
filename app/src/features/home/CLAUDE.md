# app/src/features/home — 홈 화면 (F1 첫 화면 · F10 최근 프로젝트 · v0.3.0 F26 기본 AI 안내 띠)
역할: 첫 화면 안내(새 시안 만들기·단계 바로가기)·기본 AI 안내 띠·최근 프로젝트 3개(썸네일 포함). 홈 구성·최근 목록 규칙이 바뀔 때 수정된다
설계: docs/spec/popeditor.md 공통 "홈"·F10 · v0.2.0 F21(T21.2) · v030.md F26 · s9-structure.md §6 · docs/design/ui.md · 모양 참고 prototype/v2-home.html(손으로 다시 씀, import·복사 금지)

공개 진입점: `index.ts` — `HomeScreen`(shell screens 가 씀)

의존
- 나가는 것: ipc(projects.list·open, asAppError)·projects(index: ProjectThumb·useThumbDeps)·settings(index: useAiOverview·aiLead)·ui(Icon·messages·nav·format)·domain(ProjectMeta)
- 들어오는 것: shell
- 금지: `@tauri-apps/*` 직접, 다른 feature 내부 파일, shell, prototype

| 파일 | 역할 |
|---|---|
| HomeScreen.tsx | 새 시안 만들기 → navigate("generate"), 단계 바로가기, RecentProjects 배치(목업 모양). `aiLead(ov) === "noDefault"`(연결은 있고 기본 AI 없음)일 때만 안내 띠(`role=status`·`data-testid=notice`, `I_AI_PICK_DEFAULT` + `설정 열기` → navigate("settings"), 닫기 없음) |
| RecentProjects.tsx | projects.list 에서 손상 제외 최근 3개(ProjectThumb 썸네일), 0개면 빈 상자(`I_HOME_EMPTY`·`I_HOME_RECENT_EMPTY`), 시각은 ui `formatDateTime`. 누르면 projects.open 으로 먼저 확인 → 성공 navigate("editor", id) / 손상·없음은 홈에 머물며 E_FILE_BROKEN(이름 포함). 화면을 떠난 뒤 늦은 응답 무시. 오류는 `asAppError(e, "projects")` |
| Home.module.css | 화면 스타일(안내 띠 `.notice` 면 `--hover`) |

규칙
- 문구는 `ui/messages` 카탈로그, 오류는 `formatError`. 정렬은 백엔드 순서 그대로
- 안내 띠 조건은 settings `aiLead` 하나로(배지와 같은 판정) — 홈에서 따로 계산하지 않는다
- 브라우저로 `localhost:1420` 을 열면 백엔드가 없어 E_IPC — 화면 확인은 Tauri 창 또는 가이드 가짜 ipc 웹 빌드로(가짜 백엔드는 늘 기본 AI 가 있어 띠가 안 보임)

테스트: `npm test -- features/home` (Vitest, ipc 모의) — HomeScreen.test(최근 3개·빈 상자·T26.2 띠 조건·T26.4 en·키보드)
