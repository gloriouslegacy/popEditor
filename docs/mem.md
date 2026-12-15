# 세션 메모 (갱신 2026-12-15 · 커밋 02091fe 기준)
## 끝낸 것
- 단계 5.5b 완료·끝 점검(s55b-review) 반영 · 단계 5.6 스킬(F15) 명세 확정·구조안(s56-structure, 발주 32건)·사전 확인(s56-precheck, dialog 2.8.x 고정)
- 5.6 커밋: B0 prepare 나눔·지시문 바이트 고정(bc1bd32) · C1 http once 분리(090b457) · B1 상한·코드·문구(5c6f42d) · D1 설계 문서(e1b52c6) · B4 settings `skills.builtin`(e6af1ad) · M1 목업 사용자 승인(5e9769f) · F0 화면 문구 64키(03b66d2) · B2·B3 skills 모듈 앞머리 파서(줄 허용 목록, r6 까지)·칸 검사(02091fe)
## 진행 중
- B5a 기본 스킬 4종 · B8a 깃허브 링크 형식 · B7b zip 읽기·쓰기 (셋 다 skills/mod.rs 에 한 줄씩)
## 다음에 (s56-structure §7)
- B5b store → {B6 commands(4종 밖 이름 settings 에 넘기지 않게 거름), B7a import(앞머리 직접 적은 긴 제목 60자 자르기 포함), B10 select} → B8b(skill_fetch, structure.md ai 항목 갱신) · B9 → B7c(dialog) → B8c · B11a → B11b · 화면 F1→F2→F3→{F4,F5} · F6a→F6b→F7→F8
## 열린 것
- 256KiB 지시문 상한 core·jobs 두 곳(잇는 시험 한 줄) · E_SKILL_TOTAL limit=KiB 정수(B11a) · settings 이름 규칙 skills 와 중복
- 시험 가끔 실패: `ai::usage::claude::tests::deadline_and_cancel_leave_no_process`(동시 실행 때) · FontList FontFace
- 앞서 남은 것: conform.rs 386 · `{p}` 두 곳 · 기본 템플릿 판정 두 곳 · generate 모의 데이터 한국어 템플릿 이름 · Intl 매 호출 · 시험 provider "Claude" 2곳 · prototype 껍데기 ChatGPT 점(다른 목업)
- 사용자 확인: Claude 사용량 ±1%p · 클립보드 실기 · English 최소 창 · 영어 생성·수정 · 웹뷰 날짜 · Windows 치명 대화상자(단계 7)
- 주의: 커밋 전 외부 앱 이름 0건 · `app/.vitest/` 커밋 금지 · 동시 발주 땐 바꾼 파일만 rustfmt · 안내 파일은 Write 전체 재작성
