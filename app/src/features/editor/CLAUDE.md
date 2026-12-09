# app/src/features/editor — 편집 화면 (F7·F8, 단계 4 는 자리만)
역할: 열린 프로젝트 시안 보기·최신 프리셋 다시 적용·내 템플릿 저장·자동 저장. 편집 도구(F8)·대화 수정(F7)은 다음 단계. 편집 흐름·저장 규칙이 바뀔 때 수정된다
설계: docs/spec/popeditor.md F4(내 템플릿 저장)·F10(재적용·자동 저장)·F7·F8 · docs/nav-drafts/s4-structure.md 76·77·164행·H31·H32 · docs/design/ui.md · 모양 참고 prototype/editor.html(#reapplyPreset, 손으로 다시 씀, import·복사 금지)

공개 진입점: `index.ts` — `EditorScreen`(shell screens 가 씀, needsProject), `SaveStatus`(shell 상태줄 왼쪽이 씀)

의존
- 나가는 것: ipc(projects·templates·presets·fonts·assetUrl)·canvas(DesignView·useLayouts)·ui(Modal·messages)·domain
- 들어오는 것: shell
- 금지: `@tauri-apps/*` 직접, 다른 feature 내부 파일, prototype

| 파일 | 역할 |
|---|---|
| EditorScreen.tsx | `useProject`: projects.open(id) → 상태에 한 번 담아 읽기 전용 보기(이미지 영역 `project/<id>`), 늦은 응답은 live 플래그로 버림. 열기 실패·null → E_FILE_BROKEN(파일 자리 = projects.list 에서 찾은 이름, 못 찾으면 "이 프로젝트"), 그 밖 코드는 그대로. 재적용: presets.list 에 presetSourceId 없으면 비활성+이유, 확인창(ui/Modal) → presets.get → projects.reapply → 결과로 교체(백엔드가 저장하므로 자동 저장 안 함). `useAutosave(projectId)` 연결만 — 바꾼 시안 넘기기는 F8 |
| useAutosave.ts | `(design) => void` 반환. 마지막 변경 300ms 뒤 projects.saveDesign, maxWait 1초, 저장 중 변경은 끝난 뒤 최신 값 한 번. 실패 E_SAVE·화면 state 유지·최신 값으로 30초 재시도, 성공 뒤 멈춤, null → E_FILE_BROKEN. 언마운트·프로젝트 바뀜 = 남은 변경을 이전 id 로 한 번 보내고 재시도 없음(메인 결정). 상태는 모듈 저장소 하나(useSyncExternalStore) — 늦은 이전 프로젝트 응답이 표시를 덮을 수 있음(F8 때 saver 확인) |
| SaveStatus.tsx | 저장 전 없음 → "저장 중" → "자동 저장됨 HH:MM" / 실패 formatError |
| SaveTemplateDialog.tsx | 내 템플릿 저장(ui/Modal, 열 때 이름 칸 글자 선택): trim 이름 1~40자(limits.presetNameMaxChars) → templates.save(백엔드가 이미지 src null·자리표시로 바꿈). E_REQUIRED·E_RANGE·E_DUP_NAME 칸 옆, 그 밖 버튼 근처 |
| useLayoutDeps.ts · Editor.module.css | generate 의 것 복사본(공용화는 단계 6 — s4-review §5) · 화면 스타일 |

규칙
- 수치 한계는 domain `limits` 만(자동 저장 시간 상수는 화면 전용으로 훅 안). 문구는 `ui/messages` 카탈로그, 오류는 `formatError`
- design 참조 고정. 명세 F 에 없는 컨트롤은 목업에 있어도 만들지 않는다(주 버튼 "출력"은 F9 단계)

테스트: `npm test -- features/editor` (Vitest, ipc 모의) — T4.2·T10.6·T10.7 문구(화면) · autosave.test.ts T10.2(가짜 타이머 경계값)
