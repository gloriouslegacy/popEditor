// 가이드 페이지 스크립트: 카페 예시 시뮬레이터(화면 클릭 따라하기), 표지가 첫 단계로 벌어지는 스크롤, 물어보는 글 고르기·복사, 목차 표시.
// 파일로 열어도 돌게 모듈이 아닌 일반 스크립트다. 화면에 보일 글은 HTML 에만 두고 여기서는 보이기·숨기기만 한다.
(() => {
  "use strict";

  const SCRUB = matchMedia("(min-width: 1080px) and (min-height: 560px) and (prefers-reduced-motion: no-preference)");

  // 다시 강조할 수 있는 간격 — 강조 애니메이션(0.5s × 2)과 합쳐 깜빡임을 초당 3회 미만으로 묶는다.
  const MISS_GAP_MS = 1000;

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

  function initNames(list) {
    const names = [...list.querySelectorAll("[role=tab]")];
    const select = (tab) =>
      names.forEach((n) => {
        n.setAttribute("aria-selected", String(n === tab));
        n.tabIndex = n === tab ? 0 : -1;
        document.getElementById(n.getAttribute("aria-controls")).hidden = n !== tab;
      });
    names.forEach((n, i) => {
      n.addEventListener("click", () => select(n));
      n.addEventListener("keydown", (e) => {
        const move = { ArrowLeft: -1, ArrowRight: 1 }[e.key];
        if (!move) return;
        const next = names[(i + move + names.length) % names.length];
        select(next);
        next.focus();
      });
    });
    list.hidden = false;
    select(names[0]);
  }

  function hintId(step) {
    const hint = step.querySelector("[data-guide-hint]");
    hint.id = hint.id || "guide-hint-" + step.dataset.guideStep;
    return hint.id;
  }

  function addMark(step, rect) {
    const mark = document.createElement("button");
    mark.type = "button";
    mark.className = "guide-mark";
    mark.style.left = rect.x * 100 + "%";
    mark.style.top = rect.y * 100 + "%";
    mark.style.width = rect.w * 100 + "%";
    mark.style.height = rect.h * 100 + "%";
    mark.setAttribute("aria-labelledby", hintId(step));
    step.querySelector(".pic").append(mark);
    return mark;
  }

  function bindSim(marks, tabs, prev, restart, sim) {
    tabs.forEach((tab, i) =>
      tab.addEventListener("click", () => {
        sim.go(i);
        sim.focusCurrent();
      }),
    );
    marks.forEach((mark, i) => {
      if (!mark) return;
      mark.addEventListener("click", () => {
        sim.go(i + 1);
        sim.focusCurrent();
      });
      mark.parentNode.addEventListener("click", (e) => e.target !== mark && sim.miss(mark));
    });
    prev.addEventListener("click", () => {
      sim.back();
      if (prev.disabled) sim.focusCurrent();
    });
    restart.addEventListener("click", () => {
      sim.go(0);
      sim.focusCurrent();
    });
  }

  function showPlate(steps, tabs, nav, i) {
    steps.forEach((s, n) => (s.hidden = n !== i));
    [steps, tabs].forEach((list) => list.forEach((el, n) => el.classList.toggle("later", n > i)));
    tabs.forEach((t, n) => (n === i ? t.setAttribute("aria-current", "step") : t.removeAttribute("aria-current")));
    nav.style.setProperty("--k", i);
    nav.style.color = getComputedStyle(steps[i]).color;
  }

  /** 좁은 폭에서는 캡처를 읽히는 크기로 두고 누를 곳(마지막 단계는 오른쪽 내보내기 칸)이 가운데 오게 옆으로 밀어 둔다. */
  function centerShot(step, mark) {
    const shot = step.querySelector(".shot");
    const x = mark ? mark.offsetLeft + mark.offsetWidth / 2 : shot.scrollWidth * 0.85;
    shot.scrollLeft = x - shot.clientWidth / 2;
  }

  function initSim(box) {
    const lang = box.dataset.guideSim;
    const rects = (window.popGuideTargets || {})[lang] || {};
    const steps = [...box.querySelectorAll("[data-guide-step]")];
    const missing = steps.map((s) => s.dataset.guideTarget).filter((k) => k && !rects[k]);
    if (missing.length) {
      console.error("popGuideTargets", lang, missing.join());
      return;
    }
    const nav = box.querySelector("[data-guide-sim-nav]");
    const prev = nav.querySelector("[data-guide-prev]");
    const restart = nav.querySelector("[data-guide-restart]");
    const count = nav.querySelector("[data-guide-count]");
    const tabs = [...box.querySelectorAll(".tabs button")];
    const marks = steps.map((s) => (s.dataset.guideTarget ? addMark(s, rects[s.dataset.guideTarget]) : null));
    let current = 0;
    let lastMiss = 0;

    const center = () => centerShot(steps[current], marks[current]);
    const go = (i) => {
      current = i;
      showPlate(steps, tabs, nav, i);
      marks.forEach((m) => m && m.classList.remove("is-miss"));
      prev.disabled = i === 0;
      restart.classList.toggle("guide-primary", !marks[i]);
      if (marks[i]) restart.removeAttribute("aria-describedby");
      else restart.setAttribute("aria-describedby", hintId(steps[i]));
      count.textContent = i + 1 + " / " + steps.length;
      center();
    };
    // 판이 옆에서 들어오는 중이라 초점이 화면을 옆으로 밀지 않게 한다. 아래로 내려가 누른 경우만 다음 단계의 안내 글로 되돌린다.
    const focusCurrent = () => {
      (marks[current] || restart).focus({ preventScroll: true });
      if (box.getBoundingClientRect().top < 0) document.getElementById("example").scrollIntoView();
    };
    const miss = (mark) => {
      if (Date.now() - lastMiss < MISS_GAP_MS) return;
      lastMiss = Date.now();
      mark.classList.remove("is-miss");
      void mark.offsetWidth;
      mark.classList.add("is-miss");
    };

    bindSim(marks, tabs, prev, restart, { go, focusCurrent, miss, back: () => go(current - 1) });
    addEventListener("resize", center);
    box.classList.add("on");
    nav.hidden = box.querySelector(".tabs").hidden = false;
    go(0);
    initScrub(box, tabs, () => current);
  }

  /** v 가 a → b 로 갈 때 0 → 1 로 부드럽게. */
  function ease(v, a, b) {
    const t = Math.min(1, Math.max(0, (v - a) / (b - a)));
    return t * t * (3 - 2 * t);
  }

  /** 표지 줄무늬(at 0) → 지금 단계가 열린 판 배치(at 1). 양쪽 다 판의 왼쪽 끝 위치만 다르다. */
  function drawCover(cover, at, step, rail) {
    const stripes = [...cover.querySelectorAll(".stripe")];
    const width = cover.clientWidth;
    stripes.forEach((el, i) => {
      const from = (i * width) / stripes.length;
      const to = i <= step ? i * rail : width - (stripes.length - i) * rail;
      el.style.transform = `translateX(${from + (to - from) * ease(at, 0.12, 0.78)}px)`;
    });
    cover.querySelectorAll(".strip, .panel").forEach((el, i) => {
      el.style.translate = `${(i === 2 ? 130 : -140) * ease(at, 0.02 + i * 0.05, 0.42 + i * 0.05)}% 0`;
    });
    cover.style.opacity = 1 - ease(at, 0.78, 0.97);
    cover.style.visibility = at > 0.97 ? "hidden" : "visible";
  }

  function clearCover(cover) {
    [cover, ...cover.querySelectorAll(".stripe, .strip, .panel")].forEach((el) =>
      ["transform", "translate", "opacity", "visibility"].forEach((p) => el.style.removeProperty(p)),
    );
  }

  function initScrub(box, tabs, step) {
    const stage = box.parentNode;
    const tour = stage.parentNode;
    const cover = stage.querySelector(".cover");
    let at = null;
    let last = 0;
    let frame = 0;

    const tick = (now) => {
      const dt = Math.min(0.05, (now - last) / 1000);
      const goal = Math.min(1, Math.max(0, stage.offsetTop / (tour.offsetHeight - stage.offsetHeight)));
      last = now;
      at = at === null || Math.abs(goal - at) < 0.001 ? goal : at + (goal - at) * (1 - Math.exp(-dt * 14));
      drawCover(cover, at, step(), tabs[0].offsetWidth);
      frame = at === goal ? 0 : requestAnimationFrame(tick);
    };
    const run = () => {
      tour.classList.toggle("live", SCRUB.matches);
      if (SCRUB.matches) return (frame ||= requestAnimationFrame(tick));
      cancelAnimationFrame(frame);
      frame = 0;
      at = null;
      clearCover(cover);
    };
    addEventListener("scroll", run, { passive: true });
    addEventListener("resize", run);
    SCRUB.addEventListener("change", run);
    // 표지에 덮인 채로 키보드 초점이 튜토리얼에 들어가면 판이 열린 자리로 옮긴다.
    box.addEventListener("focusin", () => SCRUB.matches && at < 0.97 && document.getElementById("example").scrollIntoView());
    run();
  }

  function trackToc(toc) {
    const list = toc.querySelector("ol");
    const links = [...toc.querySelectorAll("a")];
    const io = new IntersectionObserver(
      (entries) =>
        entries.filter((e) => e.isIntersecting).forEach((e) => {
          links.forEach((a) => {
            if (a.hash !== "#" + (e.target.id || "example")) return a.removeAttribute("aria-current");
            a.setAttribute("aria-current", "true");
            list.scrollTo({ left: a.offsetLeft });
          });
        }),
      { rootMargin: "-30% 0px -69% 0px" },
    );
    document.querySelectorAll(".tour, .manual > section").forEach((s) => io.observe(s));
  }

  function init() {
    document.querySelectorAll("[data-guide-prompt]").forEach(initCopy);
    document.querySelectorAll("[role=tablist]").forEach(initNames);
    document.querySelectorAll("[data-guide-sim]").forEach(initSim);
    document.querySelectorAll(".toc").forEach(trackToc);
  }

  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", init);
  else init();
})();
