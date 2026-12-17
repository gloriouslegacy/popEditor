# 세션 메모 (갱신 2026-12-17 · 커밋 fa3fffe 기준 · v0.3.0 구현 끝, 릴리스 준비 중)
## 끝낸 것
- v0.2.0 공개(태그 v0.2.0, release 49987809567 성공, 자산 6개)
- v0.3.0 F23~F29 모두 완료(명세 v030.md 상태 줄·로드맵 단계 9 "구현 완료 · 릴리스 대기") — 커밋 46296fa(1차)·fa3fffe(2차)
- 마감 검사 통과: npm test 2400·test:scripts·typecheck·lint 0·notices:check·cargo fmt/clippy/test 1527·guide:check·고지 재생성 차이 0
- 모듈 안내 파일 13곳 v0.3.0 기준으로 다시 씀
## 진행 중(커밋 전)
- 버전 0.3.0(Cargo.toml·Cargo.lock, cargo check 통과, 고지 지문 그대로)
- 릴리스 노트 docs/release-notes/v0.3.0.md(documenter) · 가이드 캡처 다시 찍기 guide:shots(implementer, 가짜 ipc 에 app_notices·presets_save 없음)
- 다음: 둘 받기 → 커밋·푸시 → 사용자에게 v0.3.0 태그 승인 묻기(run-policy 릴리스 매번 물어봄)
## 메인 결정(2026-12-17, 명세에 기록)
- F24: 정렬 단추는 빠른 서식과 같은 조건(폰트 복사 중만 꺼짐·AI 작업 중 켜짐)·글자 요소 아니면 자리째 숨김
- F27: 라이선스 읽기 상한 256 KiB 는 생성 스크립트 상수 · 원문 없는 크레이트 4개 LICENSE 커밋 해시 고정 · cargo metadata 기준(빠짐 없음 우선)
- zoomRules 10·200 파일 상수 · 배너 `설정 열기` 는 AI 절만
## 남은 낮음·확인 전
- 실제 웹뷰: 맞춤 상태 스크롤바·슬라이더 화살표 키·1MB 고지 그리기 지연 · settings 폴더 항목 30개 넘음(about/ 하위 폴더는 다음 판 후보)
- 검색 toLocaleLowerCase 로케일 · Rust 오류 field 소문자 약 40개(기존)
## 주의
- 루트 node_modules/·app/.vitest/ 커밋 금지 · 커밋 전 외부 앱 이름 0(scratchpad names.txt)
