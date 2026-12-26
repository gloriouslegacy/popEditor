// 가이드 모든 쪽이 함께 쓰는 동작: 목차 여닫기, 찾기, 이 쪽의 차례, 탭, 글 복사. 튜토리얼 시뮬레이터는 tutorial.js.
// 파일로 열어도 돌게 모듈이 아닌 일반 스크립트다. 화면에 보일 글은 HTML 에만 두고 여기서는 옮기거나 보이고 숨긴다.
// 첫 그림부터 `.js` 배치가 되도록 <head> 에서 부른다.
(() => {
  "use strict";

  /** 받침 27개를 첫소리로 푼 것(첫소리 차례 번호, 겹받침은 둘). `자르기` 를 치는 도중의 `잘` 도 걸리게 한다. 영어 쪽도 이 파일을 불러 한글 글자를 코드에 두지 않는다. */
  const TAILS = "0 1 0,9 2 2,12 2,18 3 5 5,0 5,6 5,7 5,9 5,16 5,17 5,18 6 7 7,9 9 10 11 12 14 15 16 17 18"
    .split(" ").map((tail) => String.fromCharCode(...tail.split(",").map((n) => 0x1100 + Number(n))));
  const FIRST_TAIL = 0x11a8;

  const letters = (s) =>
    s.toLowerCase().normalize("NFKD").replace(/[\u11a8-\u11c2]/g, (c) => TAILS[c.charCodeAt(0) - FIRST_TAIL]).replace(/\s+/g, "");

  function linkRow(href, title, page) {
    const row = document.createElement("li");
    const link = document.createElement("a");
    link.href = href;
    link.textContent = title;
    if (page) link.append(Object.assign(document.createElement("span"), { textContent: page }));
    row.append(link);
    return row;
  }

  function initMenu(toc, menu) {
    const current = toc.querySelector("[aria-current]");
    const open = (on) => {
      toc.classList.toggle("open", on);
      menu.setAttribute("aria-expanded", String(on));
    };
    menu.hidden = false;
    menu.addEventListener("click", () => {
      open(!toc.classList.contains("open"));
      if (toc.classList.contains("open")) current.focus();
    });
    toc.addEventListener("click", (e) => e.target.closest("a") && open(false));
    toc.addEventListener("focusout", (e) => e.relatedTarget && e.relatedTarget !== menu && !toc.contains(e.relatedTarget) && open(false));
    toc.addEventListener("keydown", (e) => {
      if (e.key !== "Escape" || !toc.classList.contains("open")) return;
      open(false);
      menu.focus();
    });
    toc.scrollTop = current.offsetTop - toc.clientHeight / 3;
  }

  /** 목차의 줄(쪽 이름과 절 이름)에서 제목이나 다른 말이 친 낱말을 모두 품은 것을 고른다. */
  function searchRows(toc) {
    const rows = [...toc.querySelectorAll("a")].map((a) => ({
      href: a.href,
      title: a.textContent,
      page: a.closest("ul").closest("li")?.firstElementChild.textContent,
      text: letters(`${a.textContent} ${a.dataset.words ?? ""}`),
    }));
    return (words) => rows.filter((r) => words.every((w) => r.text.includes(w)));
  }

  function initFind(find, toc) {
    const input = find.querySelector("input");
    const found = find.querySelector(".found");
    const status = found.querySelector("p");
    const list = found.querySelector("ul");
    const rowsWith = searchRows(toc);

    const search = () => {
      const words = input.value.split(/\s+/).map(letters).filter(Boolean);
      found.hidden = !words.length;
      if (!words.length) return;
      const hits = rowsWith(words);
      status.textContent = hits.length ? status.dataset.count.replace("{n}", hits.length) : status.dataset.none;
      list.replaceChildren(...hits.map((r) => linkRow(r.href, r.title, r.page)));
    };
    const clear = () => {
      input.value = "";
      found.hidden = true;
    };
    const onKey = (e) => {
      if (e.isComposing || found.hidden) return;
      const stops = [input, ...list.querySelectorAll("a")];
      const step = { ArrowDown: 1, ArrowUp: -1 }[e.key];
      if (step) stops[Math.min(stops.length - 1, Math.max(0, stops.indexOf(document.activeElement) + step))].focus();
      else if (e.key === "Enter" && e.target === input) stops[1]?.click();
      else if (e.key === "Escape") {
        clear();
        input.focus();
      } else return;
      e.preventDefault();
    };

    find.hidden = false;
    input.addEventListener("input", search);
    input.addEventListener("focus", search);
    find.addEventListener("keydown", onKey);
    find.addEventListener("focusout", (e) => e.relatedTarget && !find.contains(e.relatedTarget) && (found.hidden = true));
    list.addEventListener("click", (e) => e.target.closest("a") && clear());
    document.addEventListener("click", (e) => !find.contains(e.target) && (found.hidden = true));
  }

  function initHere(here) {
    const heads = [...document.querySelectorAll("main h2")];
    const list = here.querySelector("ul");
    list.replaceChildren(...heads.map((h) => linkRow(`#${h.id}`, h.textContent)));
    const links = [...list.querySelectorAll("a")];
    const mark = () => {
      const line = parseFloat(getComputedStyle(document.documentElement).scrollPaddingTop) + 24;
      const seen = heads.filter((h) => h.offsetHeight);
      const atEnd = scrollY > 0 && innerHeight + scrollY >= document.documentElement.scrollHeight - 2;
      const now = atEnd ? seen.at(-1) : seen.findLast((h) => h.getBoundingClientRect().top < line);
      links.forEach((a, i) => (heads[i] === now ? a.setAttribute("aria-current", "true") : a.removeAttribute("aria-current")));
    };
    here.hidden = !heads.length;
    addEventListener("scroll", mark, { passive: true });
    addEventListener("resize", mark);
    mark();
  }

  function initCopy(box) {
    const text = box.querySelector("[data-guide-prompt-text]");
    const button = box.querySelector("[data-guide-copy]");
    const ok = box.querySelector("[data-guide-copy-ok]");
    const fail = box.querySelector("[data-guide-copy-fail]");
    const show = (copied) => {
      document.querySelectorAll("[data-guide-copy-ok], [data-guide-copy-fail]").forEach((el) => (el.hidden = true));
      (copied ? ok : fail).hidden = false;
    };
    const selectText = () => {
      const range = document.createRange();
      range.selectNodeContents(text);
      const selection = window.getSelection();
      selection.removeAllRanges();
      selection.addRange(range);
      show(false);
    };
    button.hidden = false;
    button.addEventListener("click", () => {
      if (!navigator.clipboard) return selectText();
      navigator.clipboard.writeText(text.innerText).then(() => show(true), selectText);
    });
  }

  function bindTabs(tabs, select) {
    tabs.forEach((tab, i) => {
      tab.addEventListener("click", () => select(tab));
      tab.addEventListener("keydown", (e) => {
        const move = { ArrowLeft: -1, ArrowRight: 1 }[e.key];
        if (!move) return;
        const next = tabs[(i + move + tabs.length) % tabs.length];
        select(next);
        next.focus();
      });
    });
  }

  function initTabs(list) {
    const tabs = [...list.querySelectorAll("[role=tab]")];
    const panels = tabs.map((t) => document.getElementById(t.getAttribute("aria-controls")));
    const select = (tab) =>
      tabs.forEach((t, i) => {
        t.setAttribute("aria-selected", String(t === tab));
        t.tabIndex = t === tab ? 0 : -1;
        panels[i].hidden = t !== tab;
      });
    /** 주소가 가리키는 절이 고르지 않은 탭 안이면 그 탭을 고른다. */
    const reveal = (hash) => {
      const target = document.getElementById(hash.slice(1));
      const at = panels.findIndex((p) => p.hidden && p.contains(target));
      if (!target || at < 0) return;
      select(tabs[at]);
      target.scrollIntoView();
    };
    bindTabs(tabs, select);
    list.hidden = false;
    select(tabs[0]);
    reveal(location.hash);
    addEventListener("hashchange", () => reveal(location.hash));
    // 주소가 이미 그 절이면 hashchange 가 오지 않는다.
    document.addEventListener("click", (e) => {
      const link = e.target.closest("a[href]");
      if (link?.pathname === location.pathname) reveal(link.hash);
    });
  }

  function init() {
    const toc = document.querySelector(".toc");
    initMenu(toc, document.querySelector(".menu"));
    initFind(document.querySelector(".find"), toc);
    document.querySelectorAll("[role=tablist]").forEach(initTabs);
    document.querySelectorAll("[data-guide-prompt]").forEach(initCopy);
    document.querySelectorAll(".here").forEach(initHere);
  }

  document.documentElement.classList.add("js");
  document.addEventListener("DOMContentLoaded", init);
})();
