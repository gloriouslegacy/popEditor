# 세션 메모 (갱신 2026-12-16 · F5·F7·B12 커밋 기준)
## 끝낸 것
- 단계 5.5b 완료·끝 점검 · 5.6 스킬(F15) 명세·구조안(s56-structure)·사전 확인(s56-precheck)·목업 승인
- 5.6 커밋: B0~B4·M1·F0·B2·B3(~02091fe) · B5a·B8a·B7b(73de6f2) · B8b(4bf9dc7) · B5b(611607f) · B6·B7a·B10(4149040) · B9·B7c·F1(b550fe1, dialog 2.8.4 xdg-portal — 2026-12-16 사용자 확정) · B8c·B11a·B11b·B11c·F2(44e650e) · F3·F6a(c750853) · F4·F6b(990c844) · F5 가져오기 메뉴·F7 생성 입력칸 칩·B12 칩 오류 field `L_FIELD_SKILLS`(이번 커밋)
- 백엔드 F15 끝 · 화면: 스킬 절·폼·가져오기·생성 입력칸 칩. `ScreenProps.openSettings?("skills")` 로 설정 창 스킬 절 열기
## 진행 중
- F8 수정 입력칸 스킬 칩(editor — 팝업 위로, 콤보박스 id useId)
## 다음에 (s56-structure §7)
- F8 검토·커밋 → 5.6 끝 점검(architect) → 화면 정리 발주(ui/Icon dots·info·book·아래 화살표, 테마 그림자 토큰, Modal `wide`·textarea Tab 가두기 세 벌, × 26px, AddMenu·RowMenu 공용, 메뉴 위로 열기)
## 열린 것
- 사용자 확인(실측): codex `-s read-only` 가 작업 폴더 밖까지 읽는지(B11a 보안 중간) · Linux xdg-portal 대화상자 실제 열림 · Claude 사용량 ±1%p · 클립보드 실기 · English 최소 창·영어 생성·수정 · 웹뷰 날짜 · Windows 치명 대화상자(단계 7)
- 끝 점검 때 볼 것: 백엔드 오류 field 원문(language·apiKey·provider·name·skills E_TOO_MANY 등)과 `L_FIELD_*` 섞임 — 화면에 원문이 보이는 경로 조사 후 통일 여부 사용자 결정 · exists 응답에 `text` 가 늘 채워지는지 · AppFrame 스킬 절 열기 shell 시험 없음
- 낮음 묶음: storage write_atomic WARN 에 tmp 경로 · `blocking`·size_error 2~3벌 · 256KiB 상한 core·jobs 두 곳 · settings 이름 규칙 skills 와 중복 · tauri-plugin-fs 2.7.1 lock 만 고정(cargo update 주의) · 가져오는 중 창 닫으면 결과 표시만 버림
- 시험 가끔 실패: `ai::usage::claude::tests::deadline_and_cancel_leave_no_process`(동시 실행 때) · FontList FontFace
- 앞서 남은 것: conform.rs 386 · `{p}` 두 곳 · 기본 템플릿 판정 두 곳 · Intl 매 호출 · 시험 provider "Claude" 2곳
- 주의: 커밋 전 외부 앱 이름 0건 · `app/.vitest/` 커밋 금지 · 동시 발주 땐 바꾼 파일만 rustfmt · 안내 파일은 Write 전체 재작성
