// 움직이는 배치(html.motion)를 켤지 정한다. 멈춘 배치가 먼저 그려져 밀리지 않게 head 에서 defer 없이 읽는다.
// 누운 휴대폰처럼 낮은 화면은 제목과 단추가 벽 위에 다 들어가지 않아 멈춘 배치로 둔다.
(() => {
  "use strict";
  const query = matchMedia("(prefers-reduced-motion: no-preference) and (min-height: 600px)");
  const able = CSS.supports("(height: 1svh) and (translate: 0 0) and (clip-path: inset(0))");
  const apply = () => {
    document.documentElement.classList.toggle("motion", able && query.matches);
    dispatchEvent(new Event("motionchange"));
  };
  apply();
  query.addEventListener("change", apply);
  // site.js 를 못 받아 포스터 벽이 안 만들어졌으면 멈춘 배치로 되돌린다.
  addEventListener("load", () => {
    const { classList } = document.documentElement;
    if (!classList.contains("motion") || classList.contains("built")) return;
    query.removeEventListener("change", apply);
    classList.remove("motion");
  });
})();
