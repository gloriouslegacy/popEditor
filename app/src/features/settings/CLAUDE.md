# app/src/features/settings — AI 제공자 설정 화면 (F2)
역할: AI 제공자 설정 모달(3행 상태·우선순위·인증 방식·API 키)과 상태줄 배지(ConnBadge). 제공자 표시·안내 문구가 바뀔 때 수정된다
설계: docs/spec/popeditor.md F2 · docs/design/ui.md · docs/nav-drafts/f2-ai-structure.md §6 · 목업 prototype/index.html #settings #connBadge(참고만)
공개 진입점(`index.ts` 만): `SettingsDialog` · `ConnBadge` · `loadAiOverview`(앱 시작 때 1회) — 다른 화면·shell 은 이것만 쓴다

의존
- 들어오는 것: shell(AppFrame 이 상태줄에 배지, 사이드바 설정·배지 클릭으로 모달)
- 나가는 것: ipc(`settings` 묶음), ui(메시지·공통 컴포넌트)
- 금지: `@tauri-apps/*` 직접, 다른 feature 내부 파일, `shell`, `prototype/`

| 파일 | 역할 |
|---|---|
| aiStore.ts | 모듈 단위 공유 상태 + `useAiOverview()`(useSyncExternalStore). load 1회·recheck·move·setAuth·saveKey(성공 여부 boolean)·removeKey·unlockKeys·clearError, 낙관 갱신 → 응답으로 교체, 실패면 원복 + error |
| keyInput.ts | `validateKey` — 코드 포인트 1~512, 공백·제어 문자 불가(백엔드 keys.rs 규칙, U+FEFF 등은 화면이 약간 더 엄격) |
| SettingsDialog.tsx · Settings.module.css | 모달(열 때 clearError·소개 두 줄·표·안내 네 줄·다시 확인·닫기/Esc). 열면 포커스가 창으로, Tab 은 창 안에서만, 닫으면 연 버튼으로 |
| ProviderRow.tsx | 행(우선순위·상태·인증 select·API 키 칸)과 행 아래 펼침 칸(설치/로그인 안내·키 입력·키 삭제 확인) |
| ConnBadge.tsx · ConnBadge.module.css | 상태줄 배지: `AI: <기본 제공자>` + 제공자 3개 점·상태 글자, 클릭 → 모달. 상태 글자는 `statusKey(row)` 한 곳(설정 창 공용). 테스트는 shell/AppFrame.test.tsx |
| settings.logic.test.ts · SettingsDialog.test.tsx | 상태·검증·모달 렌더 테스트(ipc 모의) |

규칙
- 상태·점 색·배지·기본 제공자는 백엔드 `AiOverview` 를 표시만 한다(화면에서 다시 계산하지 않음)
- 키 원문은 입력 칸 state 에만. 상태·error·로그·props 에 남기지 않고 saveKey 가 true 일 때만 칸을 비운다. 표시는 `keyLast4` 만(문구 `{tail}`). 입력은 password·`new-password`·맞춤법/자동 고침 끔
- 키 없는 행은 API 키 선택 비활성(T2.6). `keySupported` false 행은 키 입력 대신 L_AI_KEY_UNSUPPORTED·API 키 option 비활성(제공자 id 하드코딩 금지). 하나라도 `keyLocked` 면 모든 행의 키 등록·삭제를 막는다(T2.8)
- busy 동안 바꾸는 버튼은 비활성(aiStore 는 busy 중 요청을 무시). 문구는 `L_AI_*` 카탈로그 키만(공용 삭제·취소 제외)
- 설치·로그인 안내 명령은 권한 우회 플래그 없는 것만. agy 안내는 단계 7 Windows 실측 때 다시 본다

테스트: `npm test -- features/settings` · `npm test -- shell`(배지) — 낙관 갱신·E_SAVE 원복·키 검증·T2.1·T2.5·T2.6·T2.8
