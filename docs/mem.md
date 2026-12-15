# 세션 메모 (갱신 2026-12-15 · 커밋 750d4ec 기준)
## 끝낸 것
- 단계 5.5 완료 표시(명세 F12 상태·s55 P30·로드맵 5.5) · 단계 5.5b 발주 36건 전부 커밋·푸시, 명세 F14 상태 `완료`·로드맵 5.5b `완료`
- 마지막 묶음: #29·#30·#33(c275614) · #28·#31(bcb39ca) · #32·#32b 기본 템플릿 이름 키·중복은 ko·en 두 글 비교(f9b7deb) · #35 T14.9 한글 리터럴 0 스캔(750d4ec, `L_FMT_*` 5키 추가 — 메인 결정, 화면 글 불변)
- 시험: cargo workspace 1091 · npm 65 파일 1519
## 다음에
1. 단계 5.5b 끝 구조 점검(architect) → 결과 반영
2. 로드맵 다음 단계 5.6 스킬 — 착수 전 명세 F 추가(사용자 인터뷰)
## 열린 것
- 분할 대기: platform/other.rs 350줄 · core/conform.rs 386 · presets/store.rs 500(시험 포함 상한) · assets/clipboard.rs 345
- `{p}` 토큰 Rust·TS 두 곳 · 기본 템플릿 판정 두 곳(갤러리 `builtin`·카드 id 접두) · 스캐너 `#[cfg(test)]` 비항목 오인 가능(지금 없음)·sanity 하한 50
- generate 시험 모의 데이터(result·screen·job.test)의 기본 템플릿 이름이 아직 한국어 글(DEV Missing key 경고만)
- 칩 계정 종류(S-5) · image_input 겹침 · TS shorts 필수화 · login_slot pub(super) · settings_login Err 카드 · usage/ L_CONN 조립 · ConnPopover L_CONN_TAG 조립 · platform allow(dead_code) · Intl 객체 매 호출 생성 · usage view `{used}/{limit}` 쉼표 · 시험 픽스처 provider "Claude" 2곳 · FontList FontFace 시험 가끔 실패
- 사용자 확인: Claude 사용량 ±1%p · 클립보드 실기 · English 최소 창 잘림 · 영어 요청 생성·수정 1회씩 · 실제 웹뷰 날짜 글자 · Windows 치명 대화상자 언어(단계 7)
- 주의: 커밋 전 외부 앱 이름 0건 · `app/.vitest/` 커밋 금지 · 동시 발주 땐 바꾼 파일만 rustfmt · 안내 파일은 Write 전체 재작성
