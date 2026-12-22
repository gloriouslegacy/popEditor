// 첫 화면 스크립트: 방문자 OS 로 내려받기 주 버튼·설치 탭을 고르고, 목차의 현재 절 표시·프롬프트 복사·등장 효과를 붙인다.
// 파일로 열어도 돌게 모듈이 아닌 일반 스크립트다. 화면에 보일 글은 HTML 에만 둔다.
// 스크립트가 꺼지면 두 내려받기 버튼이 같은 무게로, 두 OS 의 설치 글과 모든 내용이 처음부터 보인다.
(() => {
  "use strict";

  // Android UA 에도 Linux 가, iPhone·iPad UA 에도 Mac 이 들어 있어 이 낱말을 먼저 걸러 "모름"으로 둔다.
  function visitorOs(ua) {
    if (/Android|iPhone|iPad|Mac/.test(ua)) return "";
    if (/Windows/.test(ua)) return "windows";
    if (/Linux/.test(ua)) return "linux";
    return "";
  }

  const os = visitorOs(navigator.userAgent);

  function markPrimary() {
    if (!os) return;
    document.querySelectorAll(`[data-os="${os}"]`).forEach((a) => a.classList.add("primary"));
  }

  function setupTabs() {
    const tabs = [...document.querySelectorAll("[data-tab]")];
    if (!tabs.length) return;
    const select = (name) => {
      tabs.forEach((t) => {
        const on = t.dataset.tab === name;
        t.setAttribute("aria-selected", String(on));
        t.tabIndex = on ? 0 : -1;
      });
      document.querySelectorAll("[data-pane]").forEach((p) => {
        p.hidden = p.dataset.pane !== name;
      });
    };
    tabs.forEach((t, i) => {
      t.addEventListener("click", () => select(t.dataset.tab));
      t.addEventListener("keydown", (e) => {
        if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
        const next = tabs[(i + (e.key === "ArrowRight" ? 1 : tabs.length - 1)) % tabs.length];
        select(next.dataset.tab);
        next.focus();
      });
    });
    document.querySelectorAll(".tabs").forEach((el) => {
      el.hidden = false;
    });
    select(os || tabs[0].dataset.tab);
  }

  // file:// 이나 권한 거부로 클립보드 쓰기가 안 되면 글을 선택해 두고 직접 복사하라고 알린다.
  function setupCopy() {
    const status = document.querySelector("[data-copy-status]");
    if (!status) return;
    document.querySelectorAll(".prompt .copy").forEach((btn) => {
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

  // 목차 링크와 같은 id 의 절이 화면 가운데 줄을 지나면 그 링크에 aria-current 를 단다. 히어로에선 모두 뗀다.
  function trackToc() {
    if (!("IntersectionObserver" in window)) return;
    const links = [...document.querySelectorAll('.toc a[href*="#"]')];
    const io = new IntersectionObserver(
      (entries) => {
        entries.forEach((e) => {
          if (!e.isIntersecting) return;
          links.forEach((a) => {
            if (a.hash === `#${e.target.id}`) a.setAttribute("aria-current", "true");
            else a.removeAttribute("aria-current");
          });
        });
      },
      { rootMargin: "-40% 0px -59% 0px" },
    );
    document.querySelectorAll("[data-site-section]").forEach((s) => io.observe(s));
  }

  function reveal() {
    if (!("IntersectionObserver" in window) || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const io = new IntersectionObserver(
      (entries) => {
        entries.forEach((e) => {
          if (!e.isIntersecting) return;
          e.target.classList.add("in");
          io.unobserve(e.target);
        });
      },
      { rootMargin: "0px 0px -8% 0px" },
    );
    document.querySelectorAll(".route > li, .prompts > li, .feats > li, .numbered > li, .frame").forEach((el) => {
      el.classList.add("rv");
      io.observe(el);
    });
  }

  markPrimary();
  setupTabs();
  setupCopy();
  trackToc();
  reveal();
})();
