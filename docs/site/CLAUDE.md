# docs/site — 공개 웹 첫 화면 전용 파일(F17)

역할: GitHub Pages 루트 첫 화면(`docs/index.html` 한국어 · `docs/en/index.html` English)이 쓰는 CSS·스크립트. 첫 화면 HTML 자체는 Pages 루트라 `docs/` 와 `docs/en/` 에 둔다.
명세: docs/spec/site.md F17(T17.1~T17.8) · 공통 디자인은 `docs/guide/theme.css`(가이드와 함께 씀, 글꼴 `docs/guide/fonts/`)

파일
| 파일 | 내용 |
|---|---|
| `site.css` | 첫 화면 배치(히어로·흐름·AI 연결·프롬프트 예시·기능·내려받기), 반응형 360·768·1280 |
| `site.js` | 방문자 OS 로 내려받기 주 버튼 고르기·탭·복사·목차 현재 절·등장 효과. 모듈 아닌 일반 스크립트, 화면 글 없음 |

의존
- 허용: `../guide/theme.css`·`../guide/fonts/`·`../guide/img/<lang>/*.webp`(상대 경로로 읽기만)
- 금지: 가이드가 이 폴더를 읽는 것(가이드 zip 은 `docs/guide` 만 담음), 외부 글꼴·외부 스크립트·추적·외부 주소 그림, 인라인 스크립트

규칙
- 내려받기 링크는 `https://github.com/gloriouslegacy/popEditor/releases/latest` 고정, 버전 번호를 적지 않음. 스크립트가 꺼져도 두 버튼 보임
- 검사 훅 유지: 절 `data-site-section`, OS 버튼 `[data-os="windows|linux"]`, 주 버튼 `.btn.primary[data-os]`(전환 없이 즉시 진한 색), 등장 효과 `.rv`→`.in`
- 화면 글은 HTML 에만, 두 언어 같은 절 순서·같은 그림 수. English 글에 한글 0(`한국어` 링크 예외). 기능·설치 설명은 가이드·release.md 에 있는 사실만
- 실제 키·이메일·개인 경로·참고한 외부 앱 이름·명세 번호·AI CLI 설치 명령 금지
- 줄 수: CSS 300 · JS 350 · 함수 50 · HTML 500
- 클래스·식별자 31자 이하, 동작 줄이기 설정이면 움직임 없음

검사: `npm --prefix app run guide:check`(T17.1·T17.5) · `npm --prefix app run guide:browser`(T17.2·T17.3·T17.4·T17.8, 판정 `app/scripts/guide/site.mjs`)
