# 세션 메모 (갱신 2026-12-05 · 단계 2 진행 E1~E7·E6b 완료, git log -1 참조, origin 은 84f11f3 까지 푸시)
## 끝낸 것 (최근)
- 단계 1 완료(CI 보류). CI·Tauri 빌드는 단계 7 직전 수동 1~2회만(ci.yml workflow_dispatch 전용, 사용자 결정)
- E1~E5 core·render·내장 폰트 / E6a fonts_list / E7 put_asset·popasset 스킴(영역별 확장자·nosniff·svg CSP·폰트 CORS) / E6b 폰트 업로드·삭제(raw invoke 본문+헤더, 이름 규칙, .corrupt 보존)
- 사용자 확정: 이름에 파일명 금지 문자·예약 이름이면 저장 때 E_FILENAME(F3·F10), 엔티티 SVG 거부+안내
- 메인 결정: 프리셋 이름 중복 trim·대소문자 무시(E8a 에서 바로), 없는 항목 삭제 = 성공, 업로드 폰트 혼동 문자는 화면 출처 표시로 구분(E9)
## 열린 것
- `.claude/settings.json`(require-md) 미커밋 — 사용자 결정 대기(게이트가 에이전트 add 차단)
- 단계 4: 폰트 캐시 LRU 상한·bytes 경합 / 단계 5~6: SVG 필터 CPU 상한·usvg 이미지 로더 fs 차단 / 단계 7 직전: requireSignedVersion·install 로그 flush
- 실제 웹뷰 확인 필요(E9): raw invoke 헤더 전달·content-length, popasset Windows URL·CORS
- F9 때: 로고 키 확장자 png/jpg/svg 로 좁힘
## 다음에
- E8a presets 모듈(진행 중) → E8b 로고 업로드·ipc/presets.ts → E9 presets 화면·F11 폰트 화면(2~3건) → E10 렌더 스파이크
- 단계 3 전: C10 실측(3종 CLI) → AI 경계 결정
