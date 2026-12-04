# 세션 메모 (갱신 2026-12-04 · 단계 1 완료(CI 보류), origin/main 푸시됨, git log -1 참조)
## 끝낸 것 (최근)
- 명세 F1~F11 확정, 구조 결정(docs/design/baseline.md·release.md), 모듈 안내 7개, docs/roadmap.md
- 단계 1 D1~D10 + 보강 C1~C4 모두 검토 수용. Linux 스모크 T1.1·T1.2·T1.3·T1.5 PASS. 공개키 ID 85360C0616D040E8, secret 2개 등록됨
- 사용자 결정: 저장소 public, v0.1.0 은 1단계 완료 때 한 번. CI·Tauri 빌드는 그 직전 수동 1~2회만(ci.yml workflow_dispatch 전용), 구현 발주는 tauri build 생략
- ipc 계약: update_check {status none|available+version|failed}, update_install(E_UPDATE_VERIFY|E_UPDATE_DOWNLOAD), smoke_ready({screen,update}), app_version
- 메인 결정: 자동 설치·표식은 백엔드 smoke, 4자 이하 비밀값 전부 `*`, 표시 `코드: 문구`, AUTO_UPDATE 내려받기 실패는 표식 error=E_UPDATE_DOWNLOAD
## 열린 것
- `.claude/settings.json`(require-md) 미커밋 — 게이트가 에이전트 add 차단, 사용자가 커밋할지 결정
- 단계 7 직전 보강: requireSignedVersion(서명 버전 기록 확인 뒤), install 직전 로그 flush, smoke origin/update feed_label 중복 주석
- 낮음 보류: Linux 데이터 폴더 막힘 시 log panic(V5 전), E_TOKEN 중괄호(F4), npm 9.2 서명 검증, cargo audit
## 다음에
- 단계 2: architect 시안 데이터 형식·렌더 방식 결정 → 사용자 승인 → F11·F3
- 단계 3 전: C10 실측(3종 CLI) → AI 경계 결정
