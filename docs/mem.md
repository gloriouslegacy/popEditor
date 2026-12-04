# 세션 메모 (갱신 2026-12-05 · 단계 2 진행 E1~E9 완료, E10 진행, git log -1 참조, origin 은 84f11f3 까지 푸시)
## 끝낸 것 (최근)
- 단계 1 완료(CI 보류). CI·Tauri 빌드는 단계 7 직전 수동 1~2회만(ci.yml workflow_dispatch 전용, 사용자 결정)
- E1~E7 core·render·폰트·자산 스킴 / E6b 폰트 업로드·삭제 / E8a presets 모듈 / E8b 로고 업로드·시작 정리 / E8c ipc presets·fonts / E9a~d 프리셋 화면(목록·폼·브랜드 킷·미리보기·폰트 목록)
- 사용자 확정: 이름 금지 문자·예약 이름 E_FILENAME(F3·F10), 엔티티 SVG 거부+안내, 로고 JPG 허용(F3 반영)
- 메인 결정: 프리셋 이름 중복 trim·대소문자 무시, 없는 항목 삭제 = 성공, get/duplicate 없음 → null, 업로드 폰트 출처 표시, 첫 프리셋 자동 선택, 출력 형식 상한 4(코드 상수)
## 열린 것
- `.claude/settings.json`(require-md) 미커밋 — 사용자 결정 대기(게이트가 에이전트 add 차단)
- 실제 웹뷰 확인 필요(단계 7 CI 전 수동): raw invoke 헤더·content-length, popasset Windows URL·CORS·FontFace
- 단계 4: 폰트 캐시 LRU·bytes 경합 / 단계 5~6: 로고·첨부 픽셀 상한, SVG 필터 CPU 상한, usvg fs 차단 / 단계 7 직전: requireSignedVersion·install 로그 flush
- 크기 상한 상수(로고 10MB·폰트 30MB·outputs 4)를 limits.json 으로 옮길 후보. PresetsScreen·presets/mod.rs 줄 수 꽉 참
## 다음에
- E10a layout 줄바꿈 골든(진행 중) → E10b PNG 1장(tiny-skia)·PDF 1장(krilla) → 단계 2 완료 판정(F3·F11 완료 기준, T3.6·T11.2·T11.4 는 단계 4~6)
- 단계 3 전: C10 실측(3종 CLI) → AI 경계 결정
