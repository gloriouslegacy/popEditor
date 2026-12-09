# app/src/features/generate — 시안 생성 화면 (F4·F5·F6)
역할: 요청 입력(프롬프트·프리셋·시안 수·첨부·템플릿)·진행·실패·결과 비교 화면. 생성 흐름이나 화면 규칙이 바뀔 때 수정된다
설계: docs/spec/popeditor.md F4·F5·F6 · docs/nav-drafts/s4-structure.md 74행·H26~H29 · docs/design/ui.md · 모양 참고 prototype/generate.html(손으로 다시 씀, import·복사 금지)

공개 진입점: `index.ts` — `GenerateScreen`(shell screens 가 씀)

의존
- 나가는 것: ipc(jobs·assets·templates·presets·projects·fonts.list·fonts.layout·assetUrl·settings)·canvas(DesignView·useLayouts)·ui·domain
- 들어오는 것: shell
- 금지: `@tauri-apps/*` 직접, 다른 feature 내부 파일, prototype

| 파일 | 역할 |
|---|---|
| GenerateScreen.tsx | 왼쪽 폼(352px) + 오른쪽 상태 줄·템플릿 갤러리. 템플릿 목록·고른 템플릿(null=자동)·고른 프리셋 상태. startJob 은 아직 임시 로그(H28) |
| GenerateForm.tsx · generateDraft.ts | 프리셋(`onPresetChange`)·프롬프트(trim 후 코드포인트 1~2000)·시안 수 1~4(기본 3)·첨부, 제출 `{presetId, prompt, count, attachments}`. 버튼은 유효 + 첨부 가져오는 중 아님 |
| Attachments.tsx | 파일 추가·끌어 놓기, 형식(png/jpg/jpeg/svg/pdf/ai)·개수 즉시 거부, 크기는 ipc 가, 한 번에 하나씩 가져오기, E_FILE_BROKEN 은 빼고 진행/취소 확인, 참고만 PDF 안내. 읽어 주는 영역(status·alert) 상시, 끝나면 포커스 '파일 추가'로. 언마운트·가져오는 중 떠남 → clearTmp |
| TemplateGallery.tsx | 기본/내 템플릿 방향별 묶음, 프리셋과 방향 다름(정사각 프리셋은 표시 없음), 자동 선택 체크(끄면 프리셋 방향 첫 템플릿), 썸네일 DesignView placeholders |
| useLayoutDeps.ts | 썸네일·결과 카드 공용 `{fetch: fonts.layout, fontUrlOf(내장·업로드 assetUrl), fontVersion(폰트 목록 해시)}`, 목록 전엔 null |
| useGenerateJob.ts · ProgressPanel.tsx · FailPanel.tsx | (H28) 작업 상태 기계·진행·8원인 실패 |
| ResultGallery.tsx · VariantCard.tsx | (H29) 시안 N 카드·선택 → projects.create → editor |

규칙
- 수치 한계는 domain `limits` 만. 문구는 `ui/messages` 카탈로그(임시 상수 금지), 오류는 `formatError`
- 테스트는 늘 있는 live 영역 때문에 전역 `getByRole("alert")` 대신 내용·범위로 찾는다
- 명세 F 에 없는 컨트롤은 목업에 있어도 만들지 않는다(목업의 프리셋 관리·AI 설정 링크 안 만듦). 제공자 선택(F5 입력)은 아직 없음

테스트: `npm test -- features/generate` (Vitest, ipc 모의) — T5.2·T5.3(화면)·T4.1·T4.4(화면)
