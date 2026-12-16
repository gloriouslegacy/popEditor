# 세션 메모 (갱신 2026-12-16 12:05 · 단계 7 진행 중)
## 끝낸 것 (푸시됨)
- 단계 6 F9 완료(6c82e22) · 단계 7 구조안 + 사용자 결정 U1~U7 (adfc5d7, docs/nav-drafts/s7-structure.md 맨 위 "결정" 절이 원천)
- B6 updater flush(ba74a63) · A1 캡처 시험판(3502668) · B1 smoke.sh + 피드 linux 키(f5ad8db) · A2 가짜 데이터·시계 11장(2217896) · B5 s7-real-check.md
- P1: 앱 크레이트 Windows 교차 clippy 로컬 불가 → CI 첫 실행에서 확인(사용자 확정). AppImage 는 type2 정적, libfuse2 불필요
## 미커밋 (검토 대기)
- B2: tauri.conf.json(targets nsis+appimage), .github/workflows/ci.yml(linux job·workflow_call), smoke.ps1 주석 — 로컬 AppImage 스모크 통과(FUSE·추출). 다음 턴: reviewer + security-reviewer(CI secrets) 발주
## 다음 (s7-structure §7 순서)
- A3(jobs·layout·그린 사진/로고, e2~e5·09) — Note: A2 낮음(backend.ts fonts_list·skills_list·update_check 반환 타입 주석) → A4 → A5(en) → A6(check·pack)
- B2 검토·커밋 → B3(release.yml 바로 공개 U1, latest-json, ci concurrency 그룹 겹침 확인) → B4(release.md·노트) → ★C1 CI 첫 실행은 사용자 승인
- 안내 파일 갱신 묶음: app/CLAUDE.md(scripts/guide·smoke.sh), .github/CLAUDE.md(linux job), docs/structure.md app/scripts 줄
- ★가이드 완성되면 태그 전에 사용자에게 먼저 보여 줌(사용자 요청)
## 사용자 할 일
- s6-real-check.md · 스크래치 target 3.9G 삭제 · /tmp/guide-chrome-* 8개·/tmp/netcheck-YyTD3p 삭제 명령 안내함
## 주의
- 사용량 한도 근접(12:00 5h 95%) — 12:50 재개 뒤 이어감 · 커밋 전 외부 앱 이름 0건 · app/.vitest/ 커밋 금지 · 진행 로그 시각 date 실측 · B2 산출물 bundle/appimage 469M(git 무시)
