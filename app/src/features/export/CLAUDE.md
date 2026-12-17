# app/src/features/export — 출력 화면 (F9)
역할: 저장된 시안의 미리보기·형식·DPI·JPG 품질·저장 폴더·비디오월 분할·내보내기·결과·인쇄 화면. 출력 화면 흐름·칸 규칙이 바뀔 때 수정된다(그리기·파일 쓰기·폴더 대화상자는 백엔드 export)
설계: 명세 F9(T9.5·T9.6·T9.10 화면)·F14·v0.2.0 F21(T21.2 배치) · docs/nav-drafts/s6-structure.md §4·s8-structure.md VX1~VX4 · docs/design/ui.md · 모양 참고 prototype/v2-export.html(손으로 다시 씀, import·복사 금지)

공개 진입점: `index.ts` — `ExportScreen` 만(shell screens 가 씀, needsProject)

의존
- 나가는 것: ipc(`exporter` prepare·pickFolder·openFolder·run·printImage · projects.open · fonts.list·layout · assetUrl)·canvas(DesignView·useLayouts·useFontDeps)·ui(Icon·messages·format·nav·NoProject·Modal)·domain(OutputFormat·DesignWarning·limits)
- 들어오는 것: shell
- 금지: 다른 feature import(대체 폰트 판정·크기 표기는 같은 식을 이 폴더에 둠), `@tauri-apps/*` 직접, 경로를 백엔드로 넘기기(폴더는 대화상자로만), prototype

| 파일 | 역할 |
|---|---|
| ExportScreen.tsx · Export.module.css | 배치(왼쪽 미리보기 · 오른쪽 묶음 형식→저장→품질→비디오월 분할→인쇄 · 아래 폭 전체 고정 칸 = 결과 + 주 버튼 `내보내기`). `projects.open` 을 화면 맨 위에서 한 번(분할값·미리보기 공용), `key={projectId}`. 분할 묶음 = `{cols}열 × {rows}행`·`한 칸 px`·`분할 선 보기`(화면 상태만, 1×1·메타 없음이면 숨김). 대체 폰트 = 레이아웃 하나라도 fallback(판정 전 내보내기 끔) |
| ExportPanel.module.css | 오른쪽 묶음(제목 + 테두리 상자, 이름·값 줄)·결과 상자 모양 |
| useExport.ts | prepare → 초기값(프리셋 형식·DPI, 품질은 limits 기본). 폴더 고르기·열기·내보내기는 한 번에 하나. 늦은 응답은 세대 번호로 버림. 경고(시안 2종 + 대체 폰트)가 있으면 확인창 뒤 실행. run 이 null 이면 NoProject |
| FormatPicker.tsx · OutputFields.tsx · exportRules.ts | 형식 4개(PDF·.ai 는 페이지 상한이면 끄고 최소 DPI 안내) / DPI·JPG 품질 칸 + `PDF 페이지 mm` 줄(PDF·.ai 이고 DPI 범위 안일 때) / 기본값·범위·`pdfMinDpi`(core `preset_warnings` 와 같은 식 — 바꾸면 Rust 도)·`mmSize`(px×254÷(dpi×10) 반올림)·`tileSize`(나머지는 마지막 열·행) |
| WarnConfirm.tsx · FileList.tsx | 경고 확인창 / 결과(주 버튼 위): 완료 `저장한 파일 n개` / 실패 상자(제목·경로·E_SAVE 면 안내·다음 행동, `만든 파일 n개`, `폴더 바꾸기`)·출력 경고·폴더 열기 |
| PrintPanel.tsx · usePrint.ts · print.css | 인쇄 묶음(맞춤·실제 크기 + `실제 크기 mm` 줄 + 인쇄 단추) / printImage → 포털 영역에 그림 → load 뒤 `window.print()` 한 번 / 전역 `@media print` |

규칙
- 실제 크기 배율 `PRINT_MM_SCALE` 0.9375 는 Linux WebKitGTK 실측값이고 모든 OS 에 쓴다. Windows 는 단계 7 실측 뒤 다르면 백엔드가 배율을 돌려주게. 화면에서 OS 분기 금지
- 범위 검사는 화면에서 즉시, 백엔드가 최종. 수치는 domain `limits`, 문구는 카탈로그·`formatError`
- F9 에 없는 칸은 목업에 있어도 만들지 않는다(파일 미리 목록·진행 `{i}/{n}`·진행 막대·취소 없음 — 2026-12-17 메인 결정). 주 버튼은 `내보내기` 하나

테스트: `npm test -- features/export` — screen.test(T9.5·T21.2 묶음 순서·결과 상자)·export.test(exportRules·칸·T9.6)·preview.test(mm·한 칸 px·분할 선·1×1 숨김)·print.test(T9.10) · 실제 프린터는 사용자 수동
