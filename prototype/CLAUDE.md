# prototype/ — 버리는 GUI 목업

역할: 요구사항(docs/requirements/popeditor.md) 1단계 화면을 사용자 승인용으로 보여주는 정적 HTML. 제품 코드가 아니다(승인 후 버린다).

규칙
- 화면 하나에 html 하나, 파일당 500줄 상한.
- `.md` 를 두지 않는다. 설명은 html 안 주석으로.
- 외부 CDN·외부 폰트·네트워크 요청 없음. 인라인 CSS/JS 만, 데이터는 하드코딩 가짜 데이터.
- 제품 코드가 이 폴더를 import 하지 않는다.
- 앱 창 껍데기(#winFrame 제목줄 흉내·#sidebar 화면 이동·#statusBar)는 모든 파일에 글자까지 같은 블록으로 둔다. 표시: CSS `/* shell:start */`~`/* shell:end */`, 마크업 `<!-- shell:start -->`~`<!-- shell:end -->`. 고칠 때는 전 파일을 함께 고친다(기준 사본 projects.html).
- 화면별 상태줄 문구는 블록 밖 요소에 `data-status` 를 달아 껍데기 스크립트가 #statusLeft 로 옮기게 한다.
- 진입 파일 `index.html` 은 화면 목록과 흐름(S 번호) 안내, F1 데모 상태(#demoState).
- 새 디자인 비교안 `editor-a.html`·`editor-b.html`·`editor-c.html`(2026-12-09)은 위 껍데기 블록 규칙에서 뺀다. 파일마다 껍데기를 따로 만들고 기준은 docs/design/ui.md. 하나를 고르면 나머지 화면을 그 껍데기로 다시 만든다.
- 화면 UI 문구는 한국어.
- 서브에이전트는 이 안내 파일을 고치지 않는다.
