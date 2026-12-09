# app/src/features/editor — 편집 화면 (F7·F8, 단계 4 는 자리만)
역할: 열린 프로젝트 시안 보기·최신 프리셋 다시 적용·내 템플릿 저장·자동 저장. 편집 도구(F8)·대화 수정(F7)은 다음 단계. 편집 흐름·저장 규칙이 바뀔 때 수정된다
설계: docs/spec/popeditor.md F4(내 템플릿 저장)·F10(재적용·자동 저장)·F7·F8 · docs/nav-drafts/s4-structure.md H31·H32 행 · docs/design/ui.md · 모양 참고 prototype/editor.html(#reapplyPreset, 손으로 다시 씀, import·복사 금지)

공개 진입점: `index.ts` — `EditorScreen`(shell screens 가 씀, needsProject)

의존
- 나가는 것: ipc(projects·templates·presets·fonts·assetUrl)·canvas(DesignView·useLayouts)·ui·domain
- 들어오는 것: shell
- 금지: `@tauri-apps/*` 직접, 다른 feature 내부 파일(레이아웃 의존 훅이 필요하면 공용 위치를 메인에 묻기), prototype

| 파일 | 역할 |
|---|---|
| EditorScreen.tsx | projects.open(id) → 시안 보기(읽기 전용). 열기 실패는 E_FILE_BROKEN(파일 자리에 프로젝트 이름), 없는 id(null)도 실패로 |
| (재적용) | "최신 프리셋 다시 적용" → 확인창 → projects.reapply. 원래 프리셋이 지워졌으면 버튼 비활성 |
| SaveTemplateDialog.tsx | 내 템플릿 저장: 이름 1~40자(필수) → templates.save → 생성 화면 "내 템플릿"에 보임 |
| (H32) useAutosave.ts·SaveStatus.tsx | 변경 1초 안 저장 시작, 실패 E_SAVE·화면 유지·30초 재시도, 상태줄 표시 |

규칙
- 수치 한계는 domain `limits` 만. 문구는 `ui/messages` 카탈로그, 오류는 `formatError`
- design 참조 고정(열기 결과를 상태에 한 번 담음). 명세 F 에 없는 컨트롤은 목업에 있어도 만들지 않는다

테스트: `npm test -- features/editor` (Vitest, ipc 모의) — T4.2·T10.6(화면), (H32) T10.2
