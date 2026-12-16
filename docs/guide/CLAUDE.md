# docs/guide — 실사용자 가이드(F16)

역할: 실사용자용 한국어·English 가이드 정적 페이지. GitHub Pages(main `/docs`)로 공개되고, 릴리스 때 이 폴더가 `popeditor-guide-<버전>.zip` 으로 첨부된다(이 안내 파일은 zip 에서 뺀다).
명세: docs/spec/guide.md F16(T16.1~T16.10) · 디자인 F17(docs/spec/site.md) · 계획: docs/nav-drafts/s7-structure.md 맨 위 결정

파일
| 파일 | 내용 | 누가 바꾸나 |
|---|---|---|
| `index.html` · `en/index.html` | 본문(절 ①~⑨, 카페 예시 시뮬레이터, ② AI CLI 프롬프트 상자) | 문서 발주(D1 ko·D2 en) |
| `guide.js` | 복사 버튼·시뮬레이터. 모듈 아닌 일반 스크립트, 화면 글 없음 | impl 발주 + reviewer |
| `theme.css` | 공통 디자인(글꼴·light-dark 토큰·밴드·목차·버튼·액자·카드) — 첫 화면(`docs/index.html`)도 씀(F17) | impl 발주 |
| `guide.css` | 가이드 배치(360·768·1280)·프롬프트 상자·시뮬레이터 | impl 발주 |
| `fonts/` | Pretendard 1.3.9 부분집합 woff2 3벌 + `LICENSE.txt`(OFL) — 받은 자산, 손으로 고치지 않음 | impl 발주 |
| `img/<lang>/*.webp` · `img/<lang>/targets.js` | 앱 화면 캡처와 누를 곳 위치(생성물) | `npm --prefix app run guide:shots` 만 |

규칙
- 외부 글꼴·외부 스크립트·추적·외부 주소 이미지 금지. 파일로 열어도(zip 을 풀어서) 동작. 첫 화면 링크는 절대 주소(zip 에 첫 화면 없음)
- 스크립트는 `guide.js` 하나, HTML 안 인라인 스크립트 쓰지 않음. 화면 글은 HTML 에만
- 정적 검사기 표식(`data-guide-section`·`data-guide-example`·`data-guide-step`·`data-guide-prompt`·`data-guide-prompt-text`·`data-guide-copy`)을 지킨다
- 클래스·식별자 31자 이하, `[FST]`+숫자 꼴·설치 명령 꼴·실제 키·이메일·개인 경로·명세 번호 금지
- 링크는 `index.html` 까지 적은 상대 경로, 그림은 webp·svg
- 시뮬레이터 누를 곳 판정 영역은 24px 이상(guide.css `::before`). 액자·목차가 누를 곳 비율 위치를 밀지 않음
- 이 폴더는 `docs/site/` 를 읽지 않는다
- 줄 수: JS 350 · CSS 300 · 함수 50

검사: `npm --prefix app run guide:check`(정적, CI 릴리스는 푼 zip 에도) · `npm --prefix app run guide:browser`(헤드리스 Chrome, file·http × 폭 360·768·1280 · 시뮬레이터·복사·스크립트 끔·외부 요청 0 — 태그 전 로컬) · 스크립트 `app/scripts/guide/`
