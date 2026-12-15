# 세션 메모 (갱신 2026-12-15 · 커밋 73de6f2 기준)
## 끝낸 것
- 단계 5.5b 완료·끝 점검(s55b-review) 반영 · 단계 5.6 스킬(F15) 명세 확정·구조안(s56-structure, 발주 32건)·사전 확인(s56-precheck, dialog 2.8.x 고정)
- 5.6 커밋: B0(bc1bd32) · C1(090b457) · B1(5c6f42d) · D1(e1b52c6) · B4 settings `skills.builtin`(e6af1ad) · M1 목업 승인(5e9769f) · F0 문구 64키(03b66d2) · B2·B3 앞머리 파서·칸 검사(02091fe) · B5a 기본 스킬 4종·B8a 링크 형식·B7b zip 읽기·쓰기(73de6f2, zip 보안 r2 + EOCD 범위 넓힘·열고 나서 항목 수 다시)
## 진행 중
- B5b skills/store(목록·저장·이름 바꾸기·삭제·200개·켜기 두 경로) · B8b ai/http/skill_fetch(api.github.com GET 한 번) — 동시
## 다음에 (s56-structure §7)
- B5b 뒤 {B6 commands(4종 밖 이름 settings 에 넘기지 않게 거름), B7a import(앞머리 직접 적은 긴 제목 60자 자르기 포함), B10 select} 차례로(mod.rs) · B8b 뒤 structure.md ai 항목 갱신 · B9(B10 뒤) → B7c(dialog) → B8c · B11a → B11b · 화면 F1→F2→F3→{F4,F5} · F6a→F6b→F7→F8
## 열린 것
- 256KiB 지시문 상한 core·jobs 두 곳(잇는 시험 한 줄) · E_SKILL_TOTAL limit=KiB 정수(B11a) · settings 이름 규칙 skills 와 중복 · link 거부 글자 시험 더(낮음) · SKILL.md 상한 문구 `0.125MB`(받아들임) · zip `with_cause` 에 라이브러리 오류 문자열(낮음)
- 시험 가끔 실패: `ai::usage::claude::tests::deadline_and_cancel_leave_no_process`(동시 실행 때) · FontList FontFace
- 앞서 남은 것: conform.rs 386 · `{p}` 두 곳 · 기본 템플릿 판정 두 곳 · generate 모의 데이터 한국어 템플릿 이름 · Intl 매 호출 · 시험 provider "Claude" 2곳 · prototype 껍데기 ChatGPT 점(다른 목업)
- 사용자 확인: Claude 사용량 ±1%p · 클립보드 실기 · English 최소 창 · 영어 생성·수정 · 웹뷰 날짜 · Windows 치명 대화상자(단계 7)
- 주의: 커밋 전 외부 앱 이름 0건 · `app/.vitest/` 커밋 금지 · 동시 발주 땐 바꾼 파일만 rustfmt · 안내 파일은 Write 전체 재작성
