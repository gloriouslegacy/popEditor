# popEditor 로드맵 — 1단계 (Windows)

> 근거: docs/spec/popeditor.md (F1~F11 확정) · docs/design/baseline.md · docs/design/release.md · docs/structure.md
> 태그·릴리스는 단계 7 에서 v0.1.0 한 번 (2026-12-04 사용자 확정).
> CI·Tauri 빌드는 단계 7 직전 최종 1~2회만. ci.yml 은 수동 실행 전용, 구현 발주는 tauri build 없이 fmt·clippy·test·typecheck·lint 만 (2026-12-04 사용자 결정).
> 단계 7 직전 보강 후보: updater `requireSignedVersion`(CLI 서명에 버전 기록 여부 확인 뒤), update.rs install 직전 로그 flush.

| 단계 | 묶음 | 완료 기준 | 상태 |
|---|---|---|---|
| 1 | F1 뼈대 (D1~D10) | 로컬 검사 통과 + Linux 스모크 T1.1~T1.3·T1.5. Windows CI(T1.1~T1.5)는 단계 7 직전 수동 1~2회로 미룸(2026-12-04 사용자 결정), T1.6 은 v0.1.0 다음 릴리스 | 완료(CI 보류) |
| 2 | F11·F3 + core 크레이트 분리 (선행: 시안 데이터 형식 결정) | F3·F11 완료 기준 | 대기 |
| 3 | F2 (선행: C10 실측 → AI 경계 결정) | F2 완료 기준 | 대기 |
| 4 | F4·F5·F6·F10 | 각 F 완료 기준 | 대기 |
| 5 | F8·F7 (선행: 렌더 방식 결정) | 각 F 완료 기준 | 대기 |
| 6 | F9 | F9 완료 기준 | 대기 |
| 7 | release.yml + v0.1.0 릴리스 (사용자 태그 승인) | 초안 릴리스 → 스모크 → 공개, CI·릴리스 시도 1~2회 안 | 대기 |
| 후속 | v0.1.0 다음 릴리스 | T1.6 업데이트 실측 → F1 완료 | 대기 |

## 단계 1 발주 (수정 파일 5개 이하, 순서)
D1 Vite+React+TS 기본 → D2 검사 도구 ∥ D3 Tauri 기본 → D4 Rust 공통 → D5 데이터 폴더·단일 인스턴스 → D6 업데이트(공개키 필요) → D7 화면 ipc 경계 → D8 앱 창 껍데기 → D9 스모크 장치 → D10 CI
