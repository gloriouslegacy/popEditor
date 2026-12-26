// 튜토리얼 시뮬레이터: 캡처에 표시된 곳을 눌러 일곱 단계를 넘긴다. 누를 곳의 위치는 img/<언어>/targets.js 가 먼저 준다.
// 파일로 열어도 돌게 모듈이 아닌 일반 스크립트다. 화면에 보일 글은 HTML 에만 둔다.
(() => {
  "use strict";

  // 다시 강조할 수 있는 간격 — 강조 애니메이션(0.5s × 2)과 합쳐 깜빡임을 초당 3회 미만으로 묶는다.
  const MISS_GAP_MS = 1000;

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

  function showStep(steps, tabs, i) {
    steps.forEach((s, n) => (s.hidden = n !== i));
    tabs.forEach((t, n) => (n === i ? t.setAttribute("aria-current", "step") : t.removeAttribute("aria-current")));
  }

  /** 좁은 폭에서는 캡처를 읽히는 크기로 두고 누를 곳(마지막 단계는 오른쪽 내보내기 칸)이 가운데 오게 옆으로 밀어 둔다. */
  function centerView(step, mark) {
    const view = step.querySelector(".view");
    const x = mark ? mark.offsetLeft + mark.offsetWidth / 2 : view.scrollWidth * 0.85;
    view.scrollLeft = x - view.clientWidth / 2;
  }

  function createSim(box, steps, tabs, marks, nav) {
    const prev = nav.querySelector("[data-guide-prev]");
    const restart = nav.querySelector("[data-guide-restart]");
    const count = nav.querySelector("[data-guide-count]");
    let current = 0;
    let lastMiss = 0;

    const center = () => centerView(steps[current], marks[current]);
    const go = (i) => {
      current = i;
      showStep(steps, tabs, i);
      marks.forEach((m) => m && m.classList.remove("is-miss"));
      prev.disabled = i === 0;
      restart.classList.toggle("guide-primary", !marks[i]);
      if (marks[i]) restart.removeAttribute("aria-describedby");
      else restart.setAttribute("aria-describedby", hintId(steps[i]));
      count.textContent = i + 1 + " / " + steps.length;
      center();
    };
    // 초점이 화면을 밀지 않게 하고, 아래로 내려가 누른 경우만 다음 단계의 안내 글로 되돌린다.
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
    return go;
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
    const tabs = box.querySelector(".tabs");
    const marks = steps.map((s) => (s.dataset.guideTarget ? addMark(s, rects[s.dataset.guideTarget]) : null));
    const go = createSim(box, steps, [...tabs.children], marks, nav);
    box.classList.add("on");
    nav.hidden = tabs.hidden = false;
    go(0);
  }

  document.querySelectorAll("[data-guide-sim]").forEach(initSim);
})();
