# docs/ — 문서와 GitHub Pages 원천

역할: 설계·명세·로드맵 같은 프로젝트 문서와, GitHub Pages(main `/docs`, `.nojekyll` — 정적 파일 그대로 공개)의 원천. 공개 레포라 main 에 올리는 대로 웹에 공개된다.
원천 순서와 폴더 역할: 루트 `.claude/CLAUDE.md` 의 "문서 원천" · `docs/structure.md`

웹 페이지(정적 html, 각 폴더 CLAUDE.md 가 규칙)
| 경로 | 내용 | 명세 |
|---|---|---|
| `index.html` · `en/index.html` | 공개 첫 화면 ko·en(Pages 루트). CSS·스크립트는 `site/` | docs/spec/site.md F17 |
| `site/` | 첫 화면 전용 CSS·스크립트 | F17 |
| `guide/` | 실사용자 가이드 ko·en + 공통 디자인 `theme.css`·글꼴 `fonts/` | docs/spec/guide.md F16 · F17 |
| `feedback/` | 피드백 페이지 | `feedback/CLAUDE.md` |

규칙
- 첫 화면 HTML 은 `docs/site/CLAUDE.md` 규칙을 따른다(외부 요청 0·인라인 스크립트 금지·두 언어 같은 절 순서·English 한글 0·버전 번호 없음)
- `local/` 은 git 제외(참고한 외부 앱 조사 메모). 그 밖 폴더에 참고한 외부 앱·페이지의 이름·주소를 남기지 않는다
- `map.md` 는 자동 생성(손으로 고치지 않음), `mem.md`·`issue/lessons.md` 는 메인만
- 사용자 확정 사항은 `(YYYY-MM-DD 사용자 확정)` 으로 남기고 되돌리지 않는다

검사: `npm --prefix app run guide:check` · `npm --prefix app run guide:browser`(가이드, F17 확장 뒤 첫 화면도)
