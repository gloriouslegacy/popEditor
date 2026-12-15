# 세션 메모 (갱신 2026-12-15 · 커밋 4892254 기준)
## 끝낸 것
- 단계 5.5 방언·첨부·링크·클립보드·P15~P17 로그인·로그아웃 · F13 사용량 4연결 전부 + 명세 F13 `완료`(7ce55b6, 이전 세션 포함)
- 2026-12-15 P14 모델 목록 조회 완료: 한계값(a02ab8a) → 회사별 GET(05af288·a356a20) → 등록부·거르기(79dccb5) → `models-cache.json`(820077a·34a5b4c) → 개요 `modelsFailed`·`choice.models` 조회분(e002f99) → `settings_refresh_models`(98d64f2·3e2cee4 겹친 호출 요청 0회) → ipc `refreshModels`(bd03c35) · 안내 파일 5곳(4681e1d)
- 사용자 확정 2026-12-15: 조회 실패 땐 고정 목록 + 마지막 조회값·회색 안내 · OpenAI 조회 목록 `gpt-`·`o`+숫자, 제외 단어 8개
- 메인 결정 2026-12-15: ModelChoice 는 `&'static str` 유지 + ai 등록부(intern) · 캐시는 settings.json 읽기 전 · KeyRead·TooMany 도 실패 표시 · 기본 모델 = 고정 목록 첫 모델 · v≠1 캐시는 덮어쓰지 않음, v 없음은 손상
## 다음에
1. P18 루프백·PKCE → P19 OpenRouter(127.0.0.1 콜백 허용 [모름] 사전 확인, 토큰 저장·삭제 때 `usage.discard("openrouter")`) → P20~P22 ChatGPT
2. 화면 F1~F10(F6·F7b Note: 설정 AI 절 처음 열 때 연결마다 1회·다시 확인·키 저장 직후 `refreshModels`, `modelsFailed` 회색 안내, 조회 중 버튼 끄기) → P25 → P30 → P31
3. 남은 안내 파일: shell(상태줄 사용량 묶음)·prototype·ai(links·cli_busy)
## 열린 것
- 사용자 확인: 실제 Claude 사용량 ±1%p · 클립보드 실기 · 설정 `사용량` 묶음 실제 앱 화면
- 단계 7·P30 실측: 회사별 모델 목록 응답 모양·`limit`/`pageSize` 500 허용 · codex app-server·auth.json · agy 출력 칸(턴 수 경로 좁히기)
- 작은 것: 조회 모델 강도는 공통 강도로 검사(V-9 는 `지원 안 함`) · 앱 종료 때 모델 조회 최대 10초 남음 · 등록부 intern 4000 상한 차면 재시작까지 갱신 안 됨 · `classify::app_error`·`Reply.status` 미사용(P21) · 캐시 확인~열기 사이 심링크 TOCTOU · 테스트 대역 NoKeys 2벌·jobs 프리셋 JSON 4벌 · F13 낮음들(늦은 edited 미조회 등) · 게이트 DENY 37 감사 제안됨
- 주의: 커밋 전 외부 앱 이름 0건 · `app/.vitest/` 커밋 금지 · limits 키를 더하면 `domain.test.ts` 도 · AiOverview 필수 칸 추가 땐 화면 테스트 고정값 11곳
