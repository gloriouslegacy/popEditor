# app/src/features/export — 출력 화면 (F9)
역할: 저장된 시안의 미리보기·형식·DPI·JPG 품질·저장 폴더·내보내기·결과 파일 목록·인쇄 화면. 출력 화면 흐름·칸 규칙이 바뀔 때 수정된다(그리기·파일 쓰기·폴더 대화상자는 백엔드 export)
설계: 명세 F9(T9.5·T9.6·T9.10 화면)·F14 · docs/nav-drafts/s6-structure.md §4 · s6-precheck.md P0a(인쇄) · s6-review.md · docs/design/ui.md · 모양 참고 prototype/export.html(손으로 다시 씀, import·복사 금지)

공개 진입점: `index.ts` — `ExportScreen` 만(shell screens 가 씀, needsProject)

의존
- 나가는 것: ipc(`exporter` prepare·pickFolder·openFolder·run·printImage · projects.open · fonts.list·layout · assetUrl)·canvas(DesignView·useLayouts·useFontDeps)·ui(Icon·messages·format·nav·NoProject·Modal)·domain(OutputFormat·DesignWarning·limits)
- 들어오는 것: shell
- 금지: 다른 feature import(새 간선 없음 — 대체 폰트 판정·크기 표기는 같은 식을 이 폴더에 둠, s6-review §1-4), `@tauri-apps/*` 직접, 경로를 백엔드로 넘기기(폴더는 대화상자로만), prototype

| 파일 | 역할 |
|---|---|
| ExportScreen.tsx · Export.module.css | 배치(머리 줄 + 편집으로 돌아가기·미리보기·설정 단·아래 버튼). `key={projectId}` 로 프로젝트가 바뀌면 처음부터. 미리보기 = projects.open → useFontDeps → useLayouts → DesignView, 대체 폰트 = 레이아웃 하나라도 fallback(생성 카드와 같은 식, 판정 전에는 내보내기 끔, 못 열면 false). 폴더 줄(되돌림 안내·고르기 실패). CSS 286줄 — 더하면 새 CSS 파일로 |
| useExport.ts | prepare → 초기값(프리셋 형식·DPI, 품질은 limits 기본). 폴더 고르기·열기·내보내기는 한 번에 하나(두 번 눌러도 한 번, 취소 없음). 늦은 응답은 세대 번호로 버림. 경고(시안 2종 + 대체 폰트 = 카드 배지 3종)가 있으면 확인창 뒤 실행. run 이 null(프로젝트 사라짐)이면 NoProject |
| FormatPicker.tsx · OutputFields.tsx · exportRules.ts | 형식 4개(PDF·.ai 는 페이지 상한이면 끄고 최소 DPI 안내) / DPI·JPG 품질 칸(즉시 E_REQUIRED·E_RANGE, JPG 미선택이면 품질 끔 — 보낼 땐 prep 값) / 기본값·범위·`pdfMinDpi`(core `preset_warnings` 와 같은 정수 식 — 바꾸면 Rust 셋도)·`activeFormats`·형식 순서 `FORMATS` |
| WarnConfirm.tsx · FileList.tsx | 경고 확인창(ui Modal) / 저장한 파일 이름·크기·형식별 실패(있을 때만 role=alert)·출력 경고(W_FONT_FALLBACK·W_SVG_TEXT_FONT·W_FONT_OUTLINED)·폴더 열기(저장 0개면 상태 줄·폴더 열기 없음) |
| PrintPanel.tsx · usePrint.ts · print.css | 맞춤(기본)·실제 크기(넘치면 왼쪽 위 기준 잘림 안내) / printImage → body 바로 아래 포털 영역에 그림 → load 뒤 `window.print()` 한 번(취소·프린터 없음은 조용히, 늦은 응답 버림, 그림 load 실패는 log.warn) / 전역 `@media print`(인쇄 영역 밖 body 자식을 모두 숨김 — 다른 화면 인쇄가 생기면 고칠 것) |

규칙
- 실제 크기 배율 `PRINT_MM_SCALE` 0.9375 는 Linux WebKitGTK 실측값(P0a)이고 모든 OS 에 쓴다. Windows WebView2 는 단계 7 에 실측해 다르면 `export_print_image` 가 배율을 돌려주게 한다(s6-review Q3). 화면에서 OS 분기하지 않는다
- 범위 검사는 화면에서 즉시 하고 백엔드가 다시 한다(백엔드가 최종). 수치는 domain `limits` 만, 문구는 카탈로그·`formatError`, design 참조 고정
- 명세 F9 에 없는 칸은 목업에 있어도 만들지 않는다(만들 파일 미리 목록·진행 막대·취소 없음). 주 버튼은 `내보내기` 하나(인쇄는 보조)

테스트: `npm test -- features/export` (Vitest, ipc 모의) — screen.test(T9.5 화면·대체 폰트 경고·저장 0개·늦은 응답 버림)·export.test(exportRules·OutputFields·FormatPicker·WarnConfirm, T9.6)·print.test 13(T9.10 화면: 맞춤·실제 크기·취소·한 번만·load 실패·떠나면 영역 제거) · 실제 프린터는 사용자 수동
