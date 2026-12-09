# 세션 메모 (갱신 2026-12-09 · 커밋 git log -1 기준, origin 푸시 완료)
## 끝낸 것 (최근)
- 새 디자인 앱 적용 · Linux N1~N5 · 단계 4 백엔드 전부(H4~H19, PDF 첫 페이지 hayro→pdfium 자식 프로세스) 검토 끝
- 이번 묶음: H19 fonts_layout · H20 CSP(self·popasset·ipc, base-uri·form-action) · lineHeight 0.8~3.0(메인 결정, design-format 반영) · 상한 11키 limits.json + 앱·화면이 읽음 · H21·H22 ipc(jobs·assets·templates·projects·fonts.layout) · H23 canvas DesignView · H24 레이아웃 메모·폰트 등록(+옛 결과 안 나옴·렌더 루프 없음) · 레이아웃 타입 domain 한 벌 · projects_list·open·delete(+열 때 refit 복구 락 안, 링크 폴더 제외) · H25 는 이미 있었음
## 다음에
- 단계 4 화면: H26 생성 폼·갤러리 → H27 첨부 → H28 진행·실패 → H29 결과 → H30 프로젝트 화면 → H31 편집 자리 → H32 자동 저장 → H33(기본 10종 사용자 승인)·H34(60초 측정). 화면 발주는 ui.md·ui-rules §2~5·prototype 참고, 반환에 `화면 확인:`
- H26 에서 정할 것: 템플릿 갤러리 빈 이미지 자리 표시(prototype 보고) · H30: 손상 프로젝트 카드(id 만 앎)·T10.7 오류의 파일명 자리에 프로젝트 이름 · ListItem TS 타입 `{id, meta|null}`
- 정리 후보: 모듈마다 limit() 6곳 공용화 · fonts 30MB·로고 10MB 화면 상수 · tmp 상한 50 키 · domain Template 재수출 · 열 때 범위 검사 안 함(범위 밖 값은 자동 저장 E_FORMAT)
- 단계 7 전: pdfium 바이너리 출처·고정·검증 사용자 확인 + R6 남은 위험 4 · Windows(자식 프로세스·Job Object·.cmd argv·WebView2 CSP·popasset) · AppImage 2GiB 실측 · smoke.sh(N6)
## 열린 것
- [모름] libfuse2 없는 Ubuntu 24.04 AppImage · KWallet 잠긴 채 검색 · Claude 무료 계정 subscriptionType · codex 에 SVG 첨부 · hayro 품질 · AI 와이어 스키마에 lineHeight 없음(AI 는 안 보냄)
- 줄 수 350 닿음: error.rs·settings/commands.rs·projects/commands.rs · generate_tests 498·fonts/store 492·ai/status 463·smoke 471 · gate-auditor log 점검 미실행
