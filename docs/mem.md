# 세션 메모 (갱신 2026-12-04 · 단계 1 진행 중, git log -1 참조)
## 끝낸 것 (최근)
- 명세 F1~F11 확정, 구조 결정 확정(docs/design/baseline.md·release.md), 모듈 안내 7개, docs/roadmap.md
- 사용자 결정: 저장소 public, 태그·릴리스는 1단계 완료 때 v0.1.0 한 번(그 전 CI artifact 만), CI·릴리스 시도 1~2회 목표
- 단계 1 완료: D1 Vite·D2 lint/test·D3 Tauri·D4 오류/가림/카탈로그·D5 로그/데이터 폴더/단일 인스턴스·D7 ipc·D8a/b 앱 창·D9a 스모크 모드(Linux 실제 실행 T1.1·T1.2·T1.5 PASS)·C1~C3 검토 보강
- ipc 명령 계약: update_check {status none|available+version|failed}, update_install(실패 AppError E_UPDATE_VERIFY|E_UPDATE_DOWNLOAD), smoke_ready({screen,update}), app_version
- 메인 결정: R8 자동 설치·E_UPDATE_VERIFY·installing 표식은 백엔드 smoke 가 맡음, 4자 이하 비밀값 전부 `*`, 표시 형식 `코드: 문구`
## 열린 것
- D9a·C3 reviewer/security-reviewer 검토 중
- 사용자 대기: 서명 키 생성·공개키 전달(D6 선행), Actions secret 2개(D10 선행), `fable project require-md on`, 앱 아이콘(선택)
- 낮음 보류: Linux 데이터 폴더 막힘 시 log 플러그인 panic(V5 전), E_TOKEN 중괄호 규약(F4), npm 9.2 서명 검증 미확인, cargo audit 미실행
## 다음에
- D6 updater(공개키 받으면) → D9b smoke.ps1·fixtures(버림 키 서명 피드) → D10 ci.yml(Node 최신 22.x) → 첫 CI
- 그 뒤 단계 2: 시안 데이터 형식 결정(architect) → F11·F3
