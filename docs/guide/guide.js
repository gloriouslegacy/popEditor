// 가이드 페이지 스크립트: 프롬프트 상자 복사 버튼과 카페 예시 시뮬레이터(화면 클릭 따라하기).
// 파일로 열어도 돌게 모듈이 아닌 일반 스크립트다. 화면에 보일 글은 HTML 에만 두고 여기서는 보이기·숨기기만 한다.
(() => {
  "use strict";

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

  function hintId(step) {
    const hint = step.querySelector("[data-guide-hint]");
    hint.id = hint.id || "guide-hint-" + step.dataset.guideStep;
    return hint.id;
  }

  function addMark(step, rect) {
    const img = step.querySelector("img");
    const stage = document.createElement("div");
    stage.className = "guide-stage";
    img.replaceWith(stage);
    stage.append(img);
    const mark = document.createElement("button");
    mark.type = "button";
    mark.className = "guide-mark";
    mark.style.left = rect.x * 100 + "%";
    mark.style.top = rect.y * 100 + "%";
    mark.style.width = rect.w * 100 + "%";
    mark.style.height = rect.h * 100 + "%";
    mark.setAttribute("aria-labelledby", hintId(step));
    stage.append(mark);
    return mark;
  }

  function bindSim(marks, prev, restart, sim) {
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
    const marks = steps.map((s) => (s.dataset.guideTarget ? addMark(s, rects[s.dataset.guideTarget]) : null));
    let current = 0;
    let lastMiss = 0;

    const go = (i) => {
      current = i;
      steps.forEach((s, n) => (s.hidden = n !== i));
      marks.forEach((m) => m && m.classList.remove("is-miss"));
      prev.disabled = i === 0;
      restart.classList.toggle("guide-primary", !marks[i]);
      if (marks[i]) restart.removeAttribute("aria-describedby");
      else restart.setAttribute("aria-describedby", hintId(steps[i]));
      count.textContent = i + 1 + " / " + steps.length;
    };
    const focusCurrent = () => (marks[current] || restart).focus();
    const miss = (mark) => {
      if (Date.now() - lastMiss < MISS_GAP_MS) return;
      lastMiss = Date.now();
      mark.classList.remove("is-miss");
      void mark.offsetWidth;
      mark.classList.add("is-miss");
    };

    bindSim(marks, prev, restart, { go, focusCurrent, miss, back: () => go(current - 1) });
    box.classList.add("guide-sim-on");
    nav.hidden = false;
    go(0);
  }

  function init() {
    document.querySelectorAll("[data-guide-prompt]").forEach(initCopy);
    document.querySelectorAll("[data-guide-sim]").forEach(initSim);
  }

  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", init);
  else init();
})();
