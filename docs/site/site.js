// 첫 화면 스크립트: 방문자 OS 로 내려받기 주 버튼·설치 탭을 고르고, 탭·프롬프트 복사·목차의 현재 절 표시·포스터 벽의 움직임을 붙인다.
// 파일로 열어도 돌게 모듈이 아닌 일반 스크립트다. 화면에 보일 글은 HTML 에만 둔다.
// 스크립트가 꺼지면 세 내려받기 버튼이 같은 무게로, 세 OS 의 설치 글과 모든 내용이 처음부터 보인다.
(() => {
  "use strict";
  const $ = (s) => document.querySelector(s);
  const $$ = (s, root = document) => [...root.querySelectorAll(s)];

  // Android UA 에도 Linux 가, iPhone·iPad UA 에도 Mac 이 들어 있어 이 낱말을 먼저 걸러 "모름"으로 둔다.
  // 아이패드는 UA 에서 자기를 Mac 이라고 알리기도 해서, 여러 손가락 터치가 되는 Mac 도 "모름"이다.
  function visitorOs(ua) {
    if (/Android|iPhone|iPad/.test(ua)) return "";
    if (/Mac/.test(ua)) return navigator.maxTouchPoints > 1 ? "" : "macos";
    if (/Windows/.test(ua)) return "windows";
    if (/Linux/.test(ua)) return "linux";
    return "";
  }

  const os = visitorOs(navigator.userAgent);

  function markPrimary() {
    if (!os) return;
    $$(`[data-os="${os}"]`).forEach((a) => a.classList.add("primary"));
  }

  // 탭 묶음마다 따로 돈다. 탭이 여는 칸은 aria-controls 의 id 들이다.
  function setupTabs(list) {
    const tabs = $$("[data-tab]", list);
    const select = (tab) => {
      tabs.forEach((t) => {
        const on = t === tab;
        t.setAttribute("aria-selected", String(on));
        t.tabIndex = on ? 0 : -1;
        t.getAttribute("aria-controls").split(" ").forEach((id) => {
          document.getElementById(id).hidden = !on;
        });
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
    select(tabs.find((t) => t.dataset.tab === os) ?? tabs[0]);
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

  // 목차 링크와 같은 id 의 절이 화면 가운데 줄을 지나면 그 링크에 aria-current 를 단다. 히어로에선 모두 뗀다.
  function trackToc() {
    if (!("IntersectionObserver" in window)) return;
    const links = $$('.bar li a[href^="#"]');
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
    $$("[data-site-section]").forEach((s) => io.observe(s));
  }

  markPrimary();
  $$(".tabs").forEach(setupTabs);
  setupCopy();
  trackToc();

  const page = document.documentElement;
  const track = $(".track"), stage = $(".stage"), wall = $(".wall"), wash = $(".wash"), hero = $(".hero");
  const editor = $(".editor"), after = $(".after"), hold = $(".hold"), panel = $(".panel");
  const strips = $$(".strip");
  const tiles = [...wall.children];
  const clamp = (v) => Math.min(1, Math.max(0, v));
  const lerp = (a, b, t) => a + (b - a) * t;
  const span = (v, a, b) => {
    const t = clamp((v - a) / (b - a));
    return t * t * (3 - 2 * t);
  };
  const ratio = (t) => +t.style.getPropertyValue("--r");
  const TOTAL = tiles.reduce((a, t) => a + ratio(t), 0);
  // BAR 는 site.css 의 --bar(위에 붙는 머리 높이)와 같은 값.
  const TILT = -8, SPEED = [26, -18, 32, -22], BAR = 56;
  // 편집 화면 캡처(1280×800) 안에서 포스터가 놓인 자리(0~1).
  const ART = { x: 413 / 1280, y: 105 / 800, w: 454 / 1280, h: 642 / 800 };
  let W, S, rows, from, to, image;
  let pace = 1, paused = false, at = null, last = 0, frame = 0;

  function splitRows(n, H, gap) {
    const out = Array.from({ length: n }, (_, i) => ({ list: [], len: 0, phase: (i * 0.37) % 1, stop: 0 }));
    let sum = 0;
    tiles.forEach((t) => {
      const row = out[Math.floor(((sum + ratio(t) / 2) / TOTAL) * n)];
      sum += ratio(t);
      if (t.classList.contains("latte")) from = { row, x: row.len, w: ratio(t) * H };
      row.list.push(t);
      row.len += ratio(t) * H + gap;
    });
    return out;
  }

  // 같은 줄을 여러 벌 이어 붙여 끊김 없이 흐르게 한다. 격자에서 보이는 것은 세 번째 벌이라 그림 설명은 그 벌에만 남긴다.
  function fill(row, H, gap) {
    row.el = document.createElement("div");
    row.el.className = "row";
    row.el.style.gap = `${gap}px`;
    for (let c = 0; c < 3 + Math.ceil((W * 1.2) / row.len); c++) {
      row.list.forEach((t) => {
        const el = t.cloneNode(true);
        el.style.width = `${ratio(t) * H}px`;
        if (c !== 2) el.firstElementChild.alt = "";
        row.el.append(el);
      });
    }
    wall.append(row.el);
  }

  // 줄마다 한 바퀴 길이가 화면 폭과 같아지게 줄이면, 흐르던 줄이 그대로 양 끝이 맞는 격자가 된다.
  function build() {
    W = stage.clientWidth;
    S = stage.clientHeight;
    const n = Math.min(8, Math.max(2, Math.round(Math.sqrt((TOTAL * S) / W) - 0.2)));
    const gap = W < 700 ? 8 : 14;
    const H = (S + W * 0.16) / Math.min(n, W < 700 ? 3.6 : 3);
    $$(".row", wall).forEach((r) => r.remove());
    rows = splitRows(n, H, gap);
    let y = (S - rows.reduce((a, r) => a + ((H + gap) * W) / r.len, 0)) / 2;
    rows.forEach((r, i) => {
      r.k = W / r.len;
      r.pad = (gap * r.k) / 2;
      r.flowY = i * (H + gap) - (n * (H + gap) - gap - S) / 2;
      r.gridY = y + r.pad;
      y += (H + gap) * r.k;
      fill(r, H, gap);
    });
    const k = from.row.k;
    from = { x: from.x * k + from.row.pad, y: from.row.gridY, w: from.w * k };
    // 세로로 긴 화면에서는 편집 화면을 다 담지 않고 가운데 포스터가 읽히는 크기로 키운다.
    const w = W < S * 0.8 ? (W * 0.68) / ART.w : Math.min(W * 0.94, (S - 32) * 1.6, 1440);
    image = { x: (W - w) / 2, y: (S - w * 0.625) / 2 };
    to = { x: image.x + ART.x * w, y: image.y + ART.y * w * 0.625, w: ART.w * w };
    editor.style.width = `${w}px`;
    page.classList.add("built");
  }

  function drawWall(e, dt) {
    rows.forEach((r, i) => {
      if (e === 0) {
        r.phase += (SPEED[i % SPEED.length] * dt * pace) / r.len;
        r.stop = Math.round(r.phase);
      }
      const v = lerp(r.phase, r.stop, e);
      const k = lerp(1, r.k, e);
      const x = (v - Math.floor(v) - 2) * r.len * k + r.pad * e;
      r.el.style.transform = `translate3d(${x}px, ${lerp(r.flowY, r.gridY, e)}px, 0) scale(${k})`;
    });
  }

  // 벽 전체와 편집 화면이 같은 배율로 커져서, 벽에 걸린 한 장이 그대로 편집 중인 포스터가 된다.
  function drawZoom(e, q) {
    const max = to.w / from.w, z = max ** q, t = (z - 1) / (max - 1), s = z / max;
    const x = lerp(from.x, to.x, t), y = lerp(from.y, to.y, t), fade = span(q, 0.3, 0.9);
    wall.style.transformOrigin = q > 0 ? "0 0" : "50% 50%";
    wall.style.transform = q > 0 ? `translate3d(${x - from.x * z}px, ${y - from.y * z}px, 0) scale(${z})` : `rotate(${TILT * (1 - e)}deg)`;
    wall.style.opacity = 1 - fade;
    wash.style.opacity = fade;
    editor.style.visibility = q > 0 ? "visible" : "hidden";
    editor.style.transform = `translate3d(${x - (to.x - image.x) * s}px, ${y - (to.y - image.y) * s}px, 0) scale(${s})`;
    const shut = 100 * (1 - span(q, 0.45, 0.95));
    const edges = [ART.y, 1 - ART.x - ART.w, 1 - ART.y - ART.h, ART.x];
    editor.style.clipPath = `inset(${edges.map((edge) => `${edge * shut}%`).join(" ")})`;
  }

  function tick(now) {
    const dt = Math.min(0.05, (now - last) / 1000);
    last = now;
    const goal = clamp((BAR - track.getBoundingClientRect().top) / (track.offsetHeight - S));
    at = at === null || Math.abs(goal - at) < 0.0004 ? goal : lerp(at, goal, 1 - Math.exp(-dt * 11));
    pace = lerp(pace, paused ? 0 : 1, 1 - Math.exp(-dt * 6));
    const e = span(at, 0.03, 0.4);
    drawWall(e, dt);
    drawZoom(e, clamp((at - 0.5) / 0.4));
    after.style.opacity = span(at, 0.92, 0.96);
    [...strips, panel].forEach((el, i) => {
      el.style.translate = `${(el === panel ? 120 : -130) * span(at, 0.02 + i * 0.03, 0.2 + i * 0.03)}% 0`;
    });
    hero.style.visibility = hold.style.visibility = at > 0.33 ? "hidden" : "visible";
    frame = requestAnimationFrame(tick);
  }

  const seen = new IntersectionObserver(([en]) => {
    cancelAnimationFrame(frame);
    if (en.isIntersecting) frame = requestAnimationFrame(tick);
  });

  // 동작 줄이기를 켜거나 휴대폰을 눕혀 motion.js 가 멈춘 배치로 바꾸면 붙여 둔 값을 모두 지운다.
  function sync() {
    seen.disconnect();
    if (page.classList.contains("motion")) {
      build();
      seen.observe(track);
      return;
    }
    cancelAnimationFrame(frame);
    page.classList.remove("built");
    $$(".row", wall).forEach((r) => r.remove());
    [wall, wash, editor, after, hero, hold, panel, ...strips].forEach((el) => el.removeAttribute("style"));
    at = null;
  }

  hold.addEventListener("click", () => {
    paused = !paused;
    hold.setAttribute("aria-pressed", String(paused));
  });
  addEventListener("resize", () => {
    if (page.classList.contains("motion") && (W !== stage.clientWidth || S !== stage.clientHeight)) build();
  });
  addEventListener("motionchange", sync);
  sync();
})();
