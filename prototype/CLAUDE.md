# prototype/ — 버리는 GUI 목업

역할: 요구사항(docs/requirements/popeditor.md) 화면을 사용자 승인용으로 보여주는 정적 HTML. 제품 코드가 아니다(승인 후 버린다).
모양 기준: docs/design/ui.md (2026-12-09 확정, 편집 화면 C안 · 상단 탭 줄·큰 설정 창·라이트 테마 2026-12-10 승인) · v0.2.0 재검토는 명세 docs/spec/v020.md F21(배치 2026-12-17 승인)

규칙
- 화면 하나에 html 하나, 파일당 500줄 상한.
- `.md` 를 두지 않는다. 설명은 html 안 주석으로.
- 외부 CDN·외부 폰트·네트워크 요청 없음. 인라인 CSS/JS 만, 데이터는 하드코딩 가짜 데이터.
- 제품 코드가 이 폴더를 import 하지 않는다. 참고한 외부 앱 이름을 어디에도 쓰지 않는다.
- 앱 창 껍데기(#winFrame 제목줄 흉내·상단 탭 줄 #topNav·#statusBar)는 모든 파일에 글자까지 같은 블록으로 둔다. 표시: CSS `/* shell:start */`~`/* shell:end */`, 마크업 `<!-- shell:start -->`~`<!-- shell:end -->`. 고칠 때는 전 파일을 함께 고친다(기준 사본 editor.html, v2 는 v2-editor-a.html). 현재 화면은 `<body data-screen>` 으로.
- 큰 설정 창 틀(`setwin:start`~`setwin:end` 4곳)은 settings-ai·settings-general·settings-skills 세 파일(v2 도 세 파일)에 글자까지 같게. 라이트 테마는 블록 밖에서 색 변수만 덮어쓰고 localStorage `pe_theme` 로 공유.
- 화면별 상태줄 문구는 블록 밖 요소에 `data-status` 를 달아 껍데기 스크립트가 #statusLeft 로 옮기게 한다.
- `index.html` 은 홈 화면과 옛 AI 설정 창(#settings), F1 데모 상태(#demoState). 목업 조작 단추는 앱 창 틀 밖에만 둔다.
- 단계 5.5 목업(명세 F12): `settings-ai.html`·`settings-general.html`·`connect-flows.html`·`generate.html`. 단계 5.6: `settings-skills.html`.
- 명세 `화면:` 칸이 가리키는 요소 id 는 다시 만들 때도 지킨다.
- `editor-a.html`·`editor-b.html`·`editor-c.html` 은 2026-12-09 비교안(고치지 않음, 껍데기 규칙 밖).
- v0.2.0(F21): 대표 화면 비교안 `v2-editor-a.html`(채택, 2026-12-17)·`v2-editor-b.html`·`v2-editor-c.html`(버린 안, 고치지 않음). 나머지 화면은 `v2-<화면>.html`, 링크는 v2 끼리
- AI 패널 공통 블록(`aipanel:start`~`aipanel:end` 4곳 — CSS·머리·입력 카드·메뉴 스크립트)은 v2-editor-a·v2-generate 두 파일에 글자까지 같게, 화면마다 다른 문구는 블록 밖 `AIP` 값으로. 연결·모델 메뉴는 두 화면 같은 모양(2026-12-17 사용자 확정)
- 화면 UI 문구는 한국어. S·F 번호를 화면에 쓰지 않는다.
- 서브에이전트는 이 안내 파일을 고치지 않는다.
