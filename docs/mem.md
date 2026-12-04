# 세션 메모 (갱신 2026-12-05 · 단계 2 완료, git log -1 참조, origin 은 84f11f3 까지 푸시 — 로컬 17커밋 앞섬)
## 끝낸 것 (최근)
- 단계 1 완료(CI 보류). CI·Tauri 빌드는 단계 7 직전 수동 1~2회만(ci.yml workflow_dispatch 전용, 사용자 결정)
- 단계 2 완료: core·render·폰트(목록·업로드)·자산 스킴·presets 모듈·로고·ipc·프리셋 화면(목록·폼·브랜드 킷·미리보기·폰트 목록)·렌더 스파이크(layout 골든·PNG·PDF 실증, render.md R1 기록). 명세 F3 상태 완료
- 사용자 확정: 이름 금지 문자·예약 이름 E_FILENAME(F3·F10), 엔티티 SVG 거부+안내, 로고 JPG 허용
- 메인 결정: 프리셋 이름 중복 trim·대소문자 무시, 없는 항목 삭제 = 성공, get/duplicate 없음 → null, 업로드 폰트 출처 표시, 첫 프리셋 자동 선택, 같은 거리 굵기는 가벼운 쪽, 줄 끝은 스페이스·탭만
## 열린 것
- `.claude/settings.json`(require-md) 미커밋 — 사용자 결정 대기 / origin 푸시 — 사용자 결정 대기
- 실제 웹뷰 확인(단계 7 CI 전 수동): raw invoke 헤더·content-length, popasset Windows URL·CORS·FontFace
- 단계 4: fonts_layout(LayoutError → E_ 매핑)·canvas·폰트 캐시 LRU / 단계 5~6: 픽셀 상한·SVG 필터 CPU·usvg fs 차단·업로드 TTF 출력 확인·힌팅 / 단계 7 직전: requireSignedVersion·install 로그 flush
- 크기 상한 상수(로고 10MB·폰트 30MB·outputs 4)를 limits.json 으로 옮길 후보. PresetsScreen·presets/mod.rs·layout.rs 줄 수 꽉 참
## 다음에
- 단계 3(F2) 선행: C10 실측(3종 CLI) → AI 경계 결정 — 사용자 환경의 CLI 로그인 상태 확인 필요
- F11 남은 완료 기준(T11.2·T11.4)은 단계 4~6
