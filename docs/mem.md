# 세션 메모 (갱신 2026-12-09 · origin 푸시 완료)
## 끝낸 것 (최근)
- 단계 4 화면 전부 검토·푸시: H26 생성 폼·갤러리 · H27 첨부 · 제공자 선택 · H28 진행·실패 · H29 결과 카드 · H30 프로젝트 목록 · H31 편집 자리 · H32 자동 저장 · T10.7 홈 최근 프로젝트 · ipc 테스트 분할
- H34 60초 측정(real_cli_bench, ignore): claude 3안 중앙값 123초(5/5 성공) → 미달. 진단(14회): 시간 = 생각+JSON 출력, 이 머신 사용자 설정 effort high 를 물려받음. `--effort low` 35~38초(장식 감소·사진 Read 안 함), medium 80~95초, 모델만 바꾸면 40~62초. 문서 크기·사진·훅은 영향 없음. 결과 /tmp/claude-1000/s/808316242856/scratchpad/clidiag/
## 진행 중 (2026-12-09 사용자 확정, 명세에 아직 안 씀)
- 제공자별 모델·추론 강도 사용자 선택: 설정 창 각 제공자 줄에 기본 모델·강도 저장 + 생성 폼 제공자 칸 옆에 지금 값 표시·이번 요청만 바꾸기. 모델 = 앱 고정 목록 + 맨 위 "CLI 기본값". 강도 기본 = 낮음, 지원 안 하는 CLI 는 칸 끄고 "지원 안 함"
- 순서: CLI 옵션 조사(runner, 사용량 0) → 명세 F2·F5 에 입력·예외 쓰기(날짜) → spec-reviewer → 백엔드(settings 저장·ai run_args) → 설정 화면 → 생성 폼 → low 로 벤치 5회 재측정 + 시안 그림 사용자 품질 확인 → ai-cli.md 기록
## 그 뒤
- H33 기본 10종 사용자 승인(npm run tauri dev) · 단계 4 F 상태·로드맵 갱신
- 정리 후보: Modal·useLayoutDeps·toError·when 복사본 공용화 · limit() 6곳 · `.vh` 두 벌 · 프로젝트 썸네일 회색 · PDF 참고만 카드 알림 · 오류 조사 "은(는)" · 자동 저장 늦은 응답이 표시 덮음(F8 때) · tests/fixtures 위치·jobs 안내 파일에 bench
- 단계 7 전: pdfium 출처 · Windows(자식 프로세스·.cmd·WebView2 CSP·popasset·끌어 놓기·CLI --effort 지원) · AppImage 2GiB · smoke.sh
## 열린 것
- [모름] 실제 Tauri 웹뷰 끌어 놓기·popasset 이미지 · libfuse2 · KWallet · hayro 품질 · `--model sonnet` 별칭이 사용자 env 로 opus 가 될 수 있음
- 줄 수 350 닿음: error.rs·settings/commands.rs·projects/commands.rs · generate_tests 498·fonts/store 492
