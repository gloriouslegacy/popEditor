# app/src/features/settings — AI 제공자 설정 화면 (F2)
역할: AI 제공자 설정 모달(3행 상태·우선순위·인증 방식·API 키)과 상태줄 배지(ConnBadge). 제공자 표시·안내 문구가 바뀔 때 수정된다
설계: docs/spec/popeditor.md F2 · docs/nav-drafts/f2-ai-structure.md §6 · 목업 prototype/index.html #settings #connBadge(참고만)
공개 진입점(`index.ts` 만): `SettingsDialog` · `ConnBadge` · `loadAiOverview`(앱 시작 때 1회) — 다른 화면·shell 은 이것만 쓴다

의존
- 들어오는 것: shell(StatusBar 에 배지, 사이드바 설정·배지 클릭으로 모달)
- 나가는 것: ipc(`settings` 묶음), ui(메시지·공통 컴포넌트)
- 금지: `@tauri-apps/*` 직접, 다른 feature 내부 파일, `shell`, `prototype/`

| 파일 | 역할 |
|---|---|
| aiStore.ts | 모듈 단위 공유 상태 + `useAiOverview()`(useSyncExternalStore). load 1회·recheck·move·setAuth·saveKey·removeKey, 낙관 갱신 → 응답으로 교체, 실패면 원복 + error |
| keyInput.ts | `validateKey` — 코드 포인트 1~512, 공백·제어 문자 불가(백엔드 keys.rs 와 같은 규칙) |
| SettingsDialog.tsx · ProviderRow.tsx | 모달·행(G11b) |
| ConnBadge.tsx | 배지 문구·점 색(G12) |
| settings.logic.test.ts | 상태·검증 테스트(ipc 모의) |

규칙
- 상태·점 색·배지·기본 제공자는 백엔드 `AiOverview` 를 표시만 한다(화면에서 다시 계산하지 않음)
- 키 원문은 입력 칸에만. 상태·error·로그·props 에 남기지 않고 저장 뒤 칸을 비운다. 표시는 `keyLast4` 만
- 키 없는 행은 API 키 선택 비활성(T2.6). agy 처럼 키 방식 미지원 제공자는 키 입력 대신 안내 문구
- busy 동안 바꾸는 버튼은 비활성(aiStore 는 busy 중 요청을 무시). 문구는 `L_AI_*` 카탈로그 키만
- 설치·로그인 안내 명령은 권한 우회 플래그 없는 것만. agy 안내는 단계 7 Windows 실측 때 다시 본다

테스트: `npm test -- features/settings` — 낙관 갱신·E_SAVE 원복·키 검증·T2.6, 화면은 ipc 모의 렌더
