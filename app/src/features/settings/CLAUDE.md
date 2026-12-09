# app/src/features/settings — AI 제공자 설정 화면 (F2)
역할: AI 제공자 설정 모달(3행 상태·우선순위·인증 방식·API 키·모델·추론 강도)과 상태줄 배지(ConnBadge). 제공자 표시·안내 문구가 바뀔 때 수정된다
설계: docs/spec/popeditor.md F2 · docs/design/ui.md · docs/nav-drafts/f2-ai-structure.md §6 · 목업 prototype/index.html #settings #connBadge(참고만, 모델·강도 줄은 목업 없음)
공개 진입점(`index.ts` 만): `SettingsDialog` · `ConnBadge` · `loadAiOverview`(앱 시작 때 1회) · `useAiOverview`·`statusKey`(generate 가 씀) — 다른 화면·shell 은 이것만 쓴다

의존
- 들어오는 것: shell(AppFrame 이 상태줄에 배지, 사이드바 설정·배지 클릭으로 모달)·generate(index)
- 나가는 것: ipc(`settings` 묶음), ui(메시지·공통 컴포넌트)
- 금지: `@tauri-apps/*` 직접, 다른 feature 내부 파일, `shell`, `prototype/`

| 파일 | 역할 |
|---|---|
| aiStore.ts | 모듈 단위 공유 상태 + `useAiOverview()`(useSyncExternalStore). load 1회·recheck·move·setAuth·saveKey(성공 여부 boolean)·removeKey·unlockKeys·setModel(모델·강도 함께 보냄)·clearError, 낙관 갱신 → 응답으로 교체, 실패면 원복 + error |
| keyInput.ts | `validateKey` — 코드 포인트 1~512, 공백·제어 문자 불가 |
| SettingsDialog.tsx · Settings.module.css | 모달(열 때 clearError·소개 두 줄·표·안내 네 줄·다시 확인·닫기/Esc). 포커스 가두기, 닫으면 연 버튼으로 |
| ProviderRow.tsx | 행(우선순위·상태·인증 select·API 키 칸)·행 바로 아래 `ModelRow`(모델: 맨 위 CLI 기본값(null) + 전체 ID, 강도: 낮음~최대, efforts 비면 끔·"지원 안 함", 실패 오류는 그 줄에만, testid `model_<id>`·`effort_<id>`)·펼침 칸(설치/로그인 안내·키 입력·키 삭제 확인) |
| ConnBadge.tsx · ConnBadge.module.css | 상태줄 배지: `AI: <기본 제공자>` + 제공자 3개 점·상태 글자, 클릭 → 모달. 상태 글자는 `statusKey(row)` 한 곳. 테스트는 shell/AppFrame.test.tsx |
| settings.logic.test.ts · SettingsDialog.test.tsx | 상태·검증·모달 렌더 테스트(ipc 모의) |

규칙
- 상태·점 색·배지·기본 제공자·모델·강도 목록은 백엔드 `AiOverview` 를 표시만 한다(화면에서 다시 계산하지 않음)
- 키 원문은 입력 칸 state 에만. 상태·error·로그·props 에 남기지 않고 saveKey 가 true 일 때만 칸을 비운다. 표시는 `keyLast4` 만
- 키 없는 행은 API 키 선택 비활성(T2.6). `keySupported` false 행은 키 입력 대신 안내. 하나라도 `keyLocked` 면 모든 행의 키 등록·삭제를 막는다(T2.8)
- busy 동안 바꾸는 칸·버튼은 비활성(aiStore 는 busy 중 요청을 무시). 문구는 `L_AI_*` 카탈로그 키만(강도 라벨 `L_AI_EFFORT_*`·`L_AI_MODEL_DEFAULT` 는 generate 도 씀)
- 설치·로그인 안내 명령은 권한 우회 플래그 없는 것만. agy 안내는 단계 7 Windows 실측 때 다시 본다

테스트: `npm test -- features/settings` · `npm test -- shell`(배지) — 낙관 갱신·E_SAVE 원복·키 검증·T2.1·T2.5·T2.6·T2.8·T2.9(화면)
