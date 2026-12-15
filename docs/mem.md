# 세션 메모 (갱신 2026-12-16 · 단계 5.6 정리 끝 · F16 명세 기준)
## 끝낸 것
- 단계 5.6 스킬(F15) 완료(ec31c8a) · 끝 점검 s56-review.md(§11 사용자 답: field 키화·화면 정리 전부·× 그대로·KiB)
- 단계 6 전 정리 모두 커밋: C1b 그림자 토큰(ec38f93)·K1(a2115f0)·C1a 아이콘 17(5c87d2d)·K2(4914a8d)·C2a focusTrap·Modal wide(f4e1fa9)·D4 E_FILE_SIZE_KIB(1bd3e92)·C2b useMenuButton 위로 열기(ff8ae1f)·C3 useSkillField·SkillOverAlert(649c0e0)·C2c 죽은 코드·info 아이콘(61df407)
- 안내 파일 갱신: ui·settings·settings/skills·skillPick·generate·editor
- F16 실사용자 가이드 명세 `docs/spec/guide.md`(2026-12-16 사용자 확정 7문항, spec-reviewer 2회 반영) — 작성은 단계 7(F9 뒤), 로드맵 7 행 연결
## 다음
- 단계 6 F9 출력: 구조안(architect) → 사전 확인 → 발주 분할. F9 명령 등록은 handlers.rs
- (선택) S3 `useEditJob` 55줄 → `applyEdited` 로 뗌(고칠 때)
## 열린 것
- 사용자 확인(실측): codex `-s read-only` 작업 폴더 밖 읽기 · Linux xdg-portal 대화상자 · 웹뷰 팝업·메뉴 위치(설정 창 스크롤 상자 끝 행) · 실제 깃허브 API 1회 · 128KiB 스킬을 작은 모델로 · 라이트 그림자 0.16 · Claude 사용량 ±1%p · 클립보드 실기 · English 최소 창 · 웹뷰 날짜 · Windows 치명 대화상자(단계 7)
- K2 남은 원문 field: projects/commands.rs·create.rs·presets/mod.rs·jobs/commands_edit.rs(그 파일 고칠 때 `L_FIELD_*`, 2026-12-16 사용자 규칙)
- 레포 루트 `node_modules/`(에이전트가 잘못된 폴더에서 npm 실행) — 커밋 금지, 삭제는 사용자 승인 필요
- 낮음 묶음: storage write_atomic WARN tmp 경로 · 256KiB 상한 core·jobs 두 곳 · tauri-plugin-fs 2.7.1 lock 고정(cargo update 주의) · 가져오는 중 창 닫으면 결과 표시만 버림 · conform.rs 386 · `{p}` 두 곳 · 기본 템플릿 판정 두 곳
- 시험 가끔 실패: `ai::usage::claude::tests::deadline_and_cancel_leave_no_process`(동시 실행) · FontList FontFace
- 주의: 커밋 전 외부 앱 이름 0건 · `app/.vitest/` 커밋 금지 · vitest 는 `app/` 에서 · 동시 발주 땐 바꾼 파일만 rustfmt · 안내 파일은 Write 전체 재작성
