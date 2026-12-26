// 배포 페이지 스크립트: 묶음 고르기(주소 해시에 남김)·방문자 OS 의 내려받기 단추·CLI 탭·복사.
// 파일로 열어도 돌게 모듈이 아닌 일반 스크립트다. 화면에 보일 글은 HTML 에만 둔다.
// 첫 그림 전에 한 장면만 남기려고 head 에서 defer 없이 읽는다. 꺼지면 여섯 장면과 모든 글이 처음부터 보인다.
(() => {
  "use strict";
  const page = document.documentElement;
  const $ = (s) => document.querySelector(s);
  const $$ = (s, root = document) => [...root.querySelectorAll(s)];
  page.classList.add("js");

  // Android UA 에도 Linux 가, iPhone·iPad UA 에도 Mac 이 들어 있어 이 낱말을 먼저 걸러 "모름"으로 둔다.
  // 아이패드는 UA 에서 자기를 Mac 이라고 알리기도 해서, 여러 손가락 터치가 되는 Mac 도 "모름"이다.
  function visitorOs(ua) {
    if (/Android|iPhone|iPad/.test(ua)) return "";
    if (/Mac/.test(ua)) return navigator.maxTouchPoints > 1 ? "" : "macos";
    if (/Windows/.test(ua)) return "windows";
    if (/Linux/.test(ua)) return "linux";
    return "";
  }

  function markPrimary() {
    const os = visitorOs(navigator.userAgent);
    if (!os) return;
    $$(`[data-os="${os}"]`).forEach((a) => a.classList.add("primary"));
  }

  function setupPlaces() {
    const places = $$(".place");
    const links = $$(".places a");
    const status = $("[data-place-status]");
    const show = (place, moved) => {
      places.forEach((p) => {
        p.classList.toggle("on", p === place);
        p.classList.toggle("moved", moved && p === place);
      });
      links.forEach((a) => {
        if (a.hash === `#${place.id}`) a.setAttribute("aria-current", "true");
        else a.removeAttribute("aria-current");
      });
      // 처음 열 때는 알리지 않는다. 화면 읽기가 바뀐 장면만 듣게 한다.
      if (page.dataset.place) status.textContent = $$("h2", place)[0].textContent;
      page.dataset.place = place.id;
    };
    const fromHash = () => places.find((p) => `#${p.id}` === location.hash);
    links.forEach((a) => {
      a.addEventListener("click", (e) => {
        if (e.ctrlKey || e.metaKey || e.shiftKey) return;
        e.preventDefault();
        const place = places.find((p) => `#${p.id}` === a.hash);
        if (location.hash !== a.hash) history.pushState(null, "", a.hash);
        show(place, true);
      });
    });
    // #flow 처럼 묶음이 아닌 주소로 옮길 때는 지금 장면을 그대로 둔다.
    addEventListener("popstate", () => {
      const place = fromHash() ?? (location.hash ? undefined : places[0]);
      if (place) show(place, false);
    });
    show(fromHash() ?? places[0], false);
  }

  function setupTabs(list) {
    const tabs = $$("[role=tab]", list);
    const select = (tab) => {
      tabs.forEach((t) => {
        const on = t === tab;
        t.setAttribute("aria-selected", String(on));
        t.tabIndex = on ? 0 : -1;
        document.getElementById(t.getAttribute("aria-controls")).hidden = !on;
      });
    };
    tabs.forEach((t, i) => {
      t.addEventListener("click", () => select(t));
      t.addEventListener("keydown", (e) => {
        if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
        const next = tabs[(i + (e.key === "ArrowRight" ? 1 : tabs.length - 1)) % tabs.length];
        select(next);
        next.focus();
      });
    });
    list.hidden = false;
    select(tabs[0]);
  }

  // file:// 이나 권한 거부로 클립보드 쓰기가 안 되면 글을 선택해 두고 직접 복사하라고 알린다.
  function setupCopy() {
    const status = $("[data-copy-status]");
    $$(".copy").forEach((btn) => {
      const text = btn.previousElementSibling;
      const label = btn.textContent;
      btn.hidden = false;
      btn.addEventListener("click", async () => {
        let msg = status.dataset.ok;
        try {
          await navigator.clipboard.writeText(text.textContent);
        } catch {
          getSelection().selectAllChildren(text);
          msg = status.dataset.fail;
        }
        status.textContent = msg;
        btn.textContent = msg;
        setTimeout(() => {
          btn.textContent = label;
        }, 2000);
      });
    });
  }

  addEventListener("DOMContentLoaded", () => {
    setupPlaces();
    markPrimary();
    $$("[role=tablist]").forEach(setupTabs);
    setupCopy();
  });
})();
