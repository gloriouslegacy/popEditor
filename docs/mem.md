# 세션 메모 (갱신 2026-12-04 · 단계 2 진행 E1~E5 완료, git log -1 참조, origin 은 84f11f3 까지 푸시)
## 끝낸 것 (최근)
- 단계 1 완료(CI 보류). CI·Tauri 빌드는 단계 7 직전 수동 1~2회만(ci.yml workflow_dispatch 전용, 사용자 결정)
- 단계 2 결정 확정: design-format.md·render.md(Rust 레이아웃+SVG 화면, 한글 keep-all, Pretendard 4+Noto 2, ts-rs, AI 범위 밖 값 clamp, 스파이크 단계 2 끝)
- E1 core 크레이트·시안 타입 / E2 migrate·asset_key / E3 프리셋 검증·파일명(이름 안전 검사) / E4 ts-rs 생성·화면 domain / E5 render(font_info·svg_clean)·내장 폰트
- 사용자 확정: 이름에 파일명 금지 문자·예약 이름이면 저장 때 E_FILENAME(F3·F10), 엔티티 SVG 거부+안내
- 메인 결정: HEX 소문자 수용·대문자 저장, 이름 trim, SVG 는 <img> 로만 표시, 애매한 SVG 입력은 거부, 64KiB 상한은 CSS 값만
## 열린 것
- `.claude/settings.json`(require-md) 미커밋 — 사용자 결정 대기(게이트가 에이전트 add 차단)
- 앱 크레이트 `unused dependency popeditor-core` 경고 — 앱이 core 를 쓰면 사라짐
- 단계 5~6: SVG 필터·패턴 렌더 CPU 상한·usvg 이미지 로더 fs 차단 / 단계 7 직전: requireSignedVersion·install 로그 flush
- F9 때: 프리셋 이름 중복 대소문자 무시, 로고 키 확장자 png/jpg/svg 로 좁힘
## 다음에
- E6a fonts_list(내장) → E7 storage put_asset·popasset 스킴·AssetKey 래퍼 → E6b 업로드·삭제·캐시 → E8 presets 모듈 → E9 화면 → E10 렌더 스파이크
- 단계 3 전: C10 실측(3종 CLI) → AI 경계 결정
