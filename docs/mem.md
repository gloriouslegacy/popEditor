# 세션 메모 (갱신 2026-12-05 · 커밋 git log -1 기준, origin 은 e9fe42c 까지 푸시 — 이후 커밋 미푸시)
## 끝낸 것 (최근)
- 로그 점검 보고서(docs/archive/review-2026-12-05-logging.md) 수정 완료: ADR baseline D6-1 실패 로그(사용자 확정 — AppError 원인 칸·코드별 레벨+`.fault()`·입력 거부 INFO·검증 명령 DEBUG·ipc 백엔드 오류 재로그 안 함·AI 상태 ERROR·화면 사전 거부 INFO), 상세 docs/nav-drafts/log-policy.md
- 커밋(검토 통과): E1 error · E2 presets · E3 fonts · E4 settings·keys · E5 ai run · E6 exec·status · E7 storage · E8 boot·smoke·update · C1·C2 원인 문구·이중 기록 · T1 ipc · T2 화면 · T3 eslint no-console·no-empty · 안내 파일 6개 동기화
- 진행 방식 docs/guides/run-policy.md(커밋·푸시 보고하고 계속 · 릴리스 매번 물어봄 · 검토·다음 단계 보고하고 계속 · compact 조용히)
- 검사(마지막): cargo fmt·clippy 0·test 368 passed · npm typecheck·lint 0·test 414 passed
## 열린 것 (낮음 결함·후속)
- 사용자 답 대기: 루트 .claude/CLAUDE.md "푸시는 사용자 승인 후" 줄을 `→ docs/guides/run-policy.md` 로 바꿀지(답 전엔 푸시 안 함)
- 줄 수 초과(인라인 테스트 분리 후보): presets/store 488·fonts/store 496·settings/store 409·ai/status 463·smoke 471. error.rs 349(상한 1줄)
- 로그: 로그 캡처 테스트 장치 없음(레벨은 level()·cause() 단언만) · 화면 `err !== e` 판정 3곳 복제 · projects·assets·jobs 명령 생길 때 D6-1 적용 · RunError::app_error() 가 why 를 with_cause 로 넘기는 건 F5 · no-floating-promises 보류
- H8·H13·H17 낮음 후속(이전 메모): run.rs `알 수 없는 오류` 상수·키 없음 E_KEY·취소 재확인 · H17 읽기 상한 limits.json·is_dir 링크·rename 검증·clean_staging(H18) · H13 retry_key·Cause→ErrorCode·refit Limits 중복 · provider.rs allow(dead_code)
- 단계 7 확인: ai-cli.md 끝 절 + detail 절대 경로 가림·작업 폴더 0700·정션 · plugin-log 실제 출력 대상
## 다음에
- H4 core ai_wire·from_ai → H5 brand·conform → H12 templates → H14 prompt → H15 generate → H16 jobs 명령·Channel → H18 projects 명령 → H10·H11 → H19·H20 → 화면 H21~H32 → H33·H34
- 화면 착수 전 canvas·features/generate·projects·editor 안내 파일 작성. /tmp tmpfs — 서브에 HEAD 사본 빌드 금지 Note
