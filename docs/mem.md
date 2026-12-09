# 세션 메모 (갱신 2026-12-09 · 커밋 git log -1 기준, origin 푸시 완료)
## 끝낸 것 (최근)
- 새 디자인 앱 적용(홈·메뉴·상태줄·프리셋·AI 설정·빈 편집/출력) · Linux N1~N5 · 오류 코드 3종
- 단계 4 백엔드: H4·H5(로고 = 미리보기 크기)·H12·H14·H15(+정리)·H16(jobs 명령·Channel·JobStore)·H18(projects 명령, 로고는 presets/assets 에서)·H11(assets, 첨부 jobs 연결)·PDF 첫 페이지(hayro → pdfium 대비책, 자식 프로세스 20초·25초 자체 종료·2GiB·키 env 제거). 모두 검토 끝
- 사용자 결정 2026-12-09(명세·render.md R6 에 있음): 필수 문구 = 안전 영역 맨 아래 · PDF 는 hayro, 실패면 pdfium, 따로 띄운 프로세스
## 다음에
- 단계 4 남은 것: H19(fonts_layout) → H20(CSP) → H21~H24 ipc·화면 기반 → H26~H32 생성·편집 화면 → H33(기본 10종 사용자 승인)·H34
- 계획에 없던 것: projects_list·open·delete 명령(F10 화면 때, 열 때 canvas≠preset refit, 삭제 종단 로그) · 로고를 project.json assets 맵에 · TS 타입은 H21 에서 손으로(JobEvent 경고는 객체 `{kind,text|id}`, done 에 provider)
- 단계 7 전: pdfium 바이너리 출처·고정·검증 사용자 확인 + R6 의 남은 위험 4가지 · Windows 에서 자식 프로세스·Job Object·.cmd argv·창 생성 시점 확인 · AppImage 2GiB 여유 실측
- limits.json 에 없는 상수 모음(프롬프트 2000·첨부 10·시안 수 4·첨부 크기·PDF 면적·메모리) → core 발주 하나로 옮기기
## 열린 것
- [모름] libfuse2 없는 Ubuntu 24.04 의 AppImage · KWallet 잠긴 채 검색 · Claude 무료 계정 subscriptionType(단계 7) · 실제 창에서 새 화면 · codex 에 SVG 첨부 · hayro 품질(실제 PDF·.ai)
- 줄 수: error.rs 350(다음 코드 전 테스트 분리)·settings/commands.rs 350·generate_tests 498·presets/store 488·fonts/store 496·ai/status 463·smoke 471 · gate-auditor log 점검 미실행
