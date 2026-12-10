# prototype/ — 버리는 GUI 목업

역할: 요구사항(docs/requirements/popeditor.md) 화면을 사용자 승인용으로 보여주는 정적 HTML. 제품 코드가 아니다(승인 후 버린다).
모양 기준: docs/design/ui.md (2026-12-09 확정, 편집 화면 C안, 메뉴 상단 가로 탭 줄 2026-12-10 사용자 확정)

규칙
- 화면 하나에 html 하나, 파일당 500줄 상한.
- `.md` 를 두지 않는다. 설명은 html 안 주석으로.
- 외부 CDN·외부 폰트·네트워크 요청 없음. 인라인 CSS/JS 만, 데이터는 하드코딩 가짜 데이터.
- 제품 코드가 이 폴더를 import 하지 않는다.
- 앱 창 껍데기(#winFrame 제목줄 흉내·화면 이동 메뉴·#statusBar)는 모든 파일에 글자까지 같은 블록으로 둔다. 표시: CSS `/* shell:start */`~`/* shell:end */`, 마크업 `<!-- shell:start -->`~`<!-- shell:end -->`. 고칠 때는 전 파일을 함께 고친다(기준 사본 editor.html).
- 메뉴 이동 중(2026-12-10): 왼쪽 #sidebar → 상단 가로 탭 줄 #topNav(접기 없음, 오른쪽 끝 설정). 기준 사본 editor.html 과 settings-ai.html·connect-flows.html 을 먼저 바꾸고, 사용자 승인 뒤 나머지 파일을 같은 블록으로 맞춘다. 그 사이엔 두 블록이 섞여 있다.
- 상태줄 배지는 구독 연결 4개 점(Claude·ChatGPT·Codex·Antigravity, 명세 F12).
- 화면별 상태줄 문구는 블록 밖 요소에 `data-status` 를 달아 껍데기 스크립트가 #statusLeft 로 옮기게 한다.
- 진입 파일 `index.html` 은 홈 화면과 AI 설정 창(#settings), F1 데모 상태(#demoState). 목업 조작 단추는 앱 창 틀 밖에만 둔다.
- `settings-ai.html`(설정 AI 연결)·`connect-flows.html`(편집기 연결 고르기·ChatGPT 요금제 줄·실패 묶음)은 단계 5.5 목업(명세 F12).
- 명세 `화면:` 칸이 가리키는 요소 id 는 다시 만들 때도 지킨다.
- `editor-a.html`·`editor-b.html`·`editor-c.html` 은 2026-12-09 비교안(고치지 않음, 껍데기 규칙 밖).
- 화면 UI 문구는 한국어. S·F 번호를 화면에 쓰지 않는다.
- 서브에이전트는 이 안내 파일을 고치지 않는다.
