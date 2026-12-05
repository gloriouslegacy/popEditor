# 세션 메모 (갱신 2026-12-05 · 단계 3 완료, git log -1 참조, origin 은 3fb9243 까지 — 로컬 약 30커밋 앞섬, 푸시는 사용자 승인 대기)
## 끝낸 것 (최근)
- 단계 3(F2) 완료(Linux 기준): C10 실측(docs/design/ai-cli.md) → CLI 만·agy 유지(사용자 확정) → 구조안 A(settings 모듈, nav-drafts/f2-ai-structure.md)
- 백엔드: redact 등록부·platform 분리(프로세스·kill_tree·Windows Cred* FFI)·ai(discover·exec·파서·status 캐시·overview·keys)·settings(store·명령 6개·dto.rs)·boot 백그라운드 첫 확인
- 화면: ipc settings·aiStore(낙관 갱신·원복)·설정 모달·상태줄 ConnBadge(사이드바 설정 → 모달)
- 사용자 확정: 계정 로그인이면 키 env 빼고 실행, 첫 확인 전 배지 `AI: 확인 중`, 비Windows 키는 메모리 대역
- 메인 결정: 키 삭제·덮어쓰기 때 redact 해제 안 함, 키 삭제는 계정 로그인 저장 먼저, 확인 실패는 키 있어도 사용 불가, 재확인 최소 3초, DTO `keySupported`, 키 최소 길이는 명세대로 1자
## 열린 것
- `.claude/settings.json`(require-md) 미커밋 — 사용자 결정 대기 / origin 푸시 — 사용자 결정 대기
- 단계 7 Windows 실측: 자격 증명 왕복 테스트·.cmd 가짜 CLI·taskkill·agy 판정·codex/agy 로그인 문구·claude loginExpiresAt 형식·설치 안내 문구(claude npm·agy URL)
- 화면: settings_get 실패 시 배지는 `확인 중` 유지(모달에서 오류·다시 확인), 모달 포커스 가두기 없음
- 이전부터: 웹뷰 실측(raw invoke·popasset·FontFace), 단계 4 fonts_layout·canvas, limits.json 이전 후보, PresetsScreen·presets/mod.rs·layout.rs 줄 수 꽉 참
## 다음에
- 단계 4: F4·F5·F6·F10 (jobs 가 ai 실행 인자·응답 분류 추가 — ai/claude.rs 등 단계 4 표시)
- F11 남은 완료 기준(T11.2·T11.4)은 단계 4~6
