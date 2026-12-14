# popEditor 로드맵 — 1단계 (Windows·Linux)

> 근거: docs/spec/popeditor.md (F1~F11 확정) · docs/design/baseline.md · docs/design/release.md · docs/structure.md
> 태그·릴리스는 단계 7 에서 v0.1.0 한 번 (2026-12-04 사용자 확정).
> CI·Tauri 빌드는 단계 7 직전 최종 1~2회만. ci.yml 은 수동 실행 전용, 구현 발주는 tauri build 없이 fmt·clippy·test·typecheck·lint 만 (2026-12-04 사용자 결정).
> 단계 7 Windows 확인에 함께: AI CLI 3종 실측. agy 를 공식 설치하고 `-p /model` 이 한도를 쓰는지 본다. codex·agy 는 로그인된 상태의 출력, 이미지 입력, 3안 시간을 본다. claude 는 키 방식일 때 `auth status` 를 본다. 결과로 F2 판별 규칙을 맞춘다. Linux 확인도 함께: AppImage 에서 CLI 3종 상태·한글 조합 입력·빈 화면 여부(linux-release.md L7).
> 단계 7 직전 보강 후보: updater `requireSignedVersion`(CLI 서명에 버전 기록 여부 확인 뒤), update.rs install 직전 로그 flush.
> 단계 5~6(렌더·출력) 착수 때 함께: 업로드 PNG/JPG 로고·첨부 픽셀 수 상한(디코드 폭탄, E8b 보류분), SVG 필터(feGaussianBlur·feTurbulence 등)·패턴·마스크 중첩의 렌더 CPU·메모리 상한과 타임아웃, usvg 이미지 로더가 `std::fs` 를 타지 않게 설정(E5 보안 검토 보류분).

| 단계 | 묶음 | 완료 기준 | 상태 |
|---|---|---|---|
| 1 | F1 뼈대 (D1~D10) | 로컬 검사 통과 + Linux 스모크 T1.1~T1.3·T1.5. Windows CI(T1.1~T1.5)는 단계 7 직전 수동 1~2회로 미룸(2026-12-04 사용자 결정), T1.6 은 v0.1.0 다음 릴리스 | 완료(CI 보류) |
| 2 | F11·F3 + core 크레이트 분리 (선행 결정 완료: design-format·render 확정) | F3·F11 완료 기준 | 완료(2026-12-05: F3 완료 — T3.6 은 F10 때 / F11 은 목록·업로드·형식 거부까지, 편집기·PNG·PDF·.ai 일치(T11.2·T11.4)는 단계 4~6. 렌더 스파이크 통과 — render.md R1) |
| 3 | F2 (선행: C10 실측 → AI 경계 결정 — 2026-12-05 완료: CLI 만, agy 유지·실측은 단계 7) | F2 완료 기준 | 완료(2026-12-05: Linux 기준. Windows 실측 항목은 단계 7 — spec F2 상태 줄) |
| 4 | F4·F5·F6·F10 (구조안 docs/nav-drafts/s4-structure.md, 발주 H1~H34) | 각 F 완료 기준 | 완료(2026-12-09: 기본 10종 사용자 승인, 60초 중앙값 40.1초, 제공자별 모델·추론 강도 추가. 남음: T5.13 실제 CLI 실측(선택)·Windows 실측은 단계 7) |
| 4 와 나란히 | Linux 지금분 N1~N5(키링 저장·CLI 환경 정리·치명 대화상자·로그 폴더 실패·키 안내 문구, 구조안 docs/nav-drafts/linux-release.md §5, v0.1.0 에 Linux AppImage 포함 2026-12-09 사용자 확정) | 각 N 완료 기준(같은 문서 §5) | 완료(2026-12-09: N1~N5·N1b·N1c 완료 기준 격리 실행 통과. N6~N8 은 단계 7) |
| 5 | F8·F7 (렌더 방식 확정(render.md), 단계 2 끝 스파이크 결과 반영) | 각 F 완료 기준 | 완료(2026-12-10) |
| 5.5 | F12 AI 직접 연결(명세 F12) + F13 AI 사용량 표시(명세 F13, 2026-12-14 사용자 확정) + 앱 창 메뉴를 왼쪽 사이드바에서 상단 가로 탭 줄로(2026-12-10 사용자 확정, 공통 앱 창) · 이전 기록: F2 직접 연결(2026-12-10 사용자 확정 — 단계 5 끝낸 뒤 바로, v0.1.0 범위): API 키 직접 호출(Anthropic·OpenAI·Google — 키 방식은 CLI 대신 직접 호출, CLI 는 계정 로그인 전용) · ChatGPT 로그인(OAuth) · OpenRouter 무료 연결. Claude 로그인은 직접 OAuth 없이 설치된 Claude Code CLI 의 계정 로그인으로 유지(직접 OAuth 는 약관 확인 뒤 별도 판단). 채용 범위: AI '연결 방식'(구독 연결 카드·CLI 로그인 버튼·ChatGPT OAuth·API 키 직접 호출·OpenRouter 무료, 설정 화면 구성 포함)을 전부 따르고 우리 규칙만 예외(키는 OS 키링만·유료 로그인 동의 장치 없음·권한 우회 플래그 없음·claude 잠금 플래그 유지). 로컬 AI·사용자 지정 엔드포인트·이미지 생성·검색·스킬은 채용 안 함(2026-12-10 사용자 확정). 설정 화면에 '로그인' 버튼 추가 — 설치된 CLI 의 로그인 명령(claude auth login·codex login)을 앱이 대신 실행해 브라우저 로그인을 띄움(2026-12-10 사용자 확정). 평문 키 저장·종량제 동의 게이트는 넣지 않음. 착수 전 명세 F2 재작성·ai 모듈 경계 ADR·공급자 약관(구독 로그인을 서드파티 앱에서 쓰는 것 허용 여부) 확인 | F2 갱신 완료 기준 | 대기 |
| 5.6 | 스킬(2026-12-10 사용자 확정 — 5.5 다음, v0.1.0 범위): AI 에게 주는 작업 설명서(SKILL.md). 스스로 쓰기 = 켜 두면 요청에 본문을 넣음, 부를 때만 = 입력칸에서 `/`·`$` 로 골랐을 때만. 쓰는 곳 시안 생성·대화 수정. 추가 = 폴더·zip·글 붙여넣기·공개 깃허브 링크, 새로 만들기·켜기·검색·내보내기. 스크립트는 저장·실행 안 함. 기본 스킬은 포스터·배너용으로 새로 씀. 착수 전 명세 F 추가 | 명세 F 완료 기준 | 대기 |
| 6 | F9 | F9 완료 기준 | 대기 |
| 7 | release.yml + v0.1.0 릴리스 (사용자 태그 승인) + 실사용자 가이드(작성 원칙: 제공사 AI CLI 의 설치 필요성·설치 방법은 가이드에 직접 적지 않고 그 제공사 AI 에게 묻거나 검색하도록 안내 — 2026-12-09 사용자 확정) | 초안 릴리스 → 스모크 → 공개, CI·릴리스 시도 1~2회 안. Linux: AppImage 스모크·`latest.json` 두 OS 키(N6~N8) | 대기 |
| 후속 | v0.1.0 다음 릴리스 | T1.6 업데이트 실측(Windows·Linux 두 OS) → F1 완료 | 대기 |
| 후속 | Grok CLI 제공자 추가(v0.1.0 다음 버전, 2026-12-09 사용자 확정) | 착수 전 명세 F 추가와 실측(로그인 판별·이미지 전달·무료 계정 범위, docs/design/ai-cli.md "추가 후보" 절) | 대기 |

## 단계 1 발주 (수정 파일 5개 이하, 순서)
D1 Vite+React+TS 기본 → D2 검사 도구 ∥ D3 Tauri 기본 → D4 Rust 공통 → D5 데이터 폴더·단일 인스턴스 → D6 업데이트(공개키 필요) → D7 화면 ipc 경계 → D8 앱 창 껍데기 → D9 스모크 장치 → D10 CI

## 단계 2 발주 (수정 파일 5개 이하, 순서)
E1 core 크레이트 분리+시안 타입(fixture 왕복) → E2 형식 버전·마이그레이션·자산 키 → E3 프리셋 타입·검증·파일명 규칙·limits.json → E4 ts-rs 생성+화면 domain → E5 render 크레이트 뼈대(font_info·svg_clean·내장 폰트) → E6 Rust fonts 모듈+ipc/fonts.ts → E7 자산 put_asset+popasset 스킴 → E8 Rust presets 모듈+ipc/presets.ts → E9 presets 화면·F11 폰트 목록 화면(2~3건) → E10 렌더 스파이크(layout 줄바꿈 골든 + PNG 1장 + PDF 1장, Linux 테스트만)
