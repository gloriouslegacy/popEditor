'use strict';
const $ = id => document.getElementById(id);

// ko·en 은 같은 키를 가진다. 목업 그림은 한국어라 영어 문구에 화면 속 한국어 이름을 함께 적는다
const L = {
  ko: {
    title: 'popEditor 화면 시안 체험과 의견 (목업)',
    issueTitle: 'popEditor 화면 시안(목업) 의견',
    langGroup: '언어',
    h1: 'popEditor 화면 시안(목업)을 보고 의견을 들려주세요',
    intro1: 'popEditor는 매장 화면(DID)·포스터 같은 홍보물 시안을 AI에게 맡겨 만들고, 대화나 직접 편집으로 고친 뒤 PNG·JPG·PDF 파일로 내보내는 PC용 앱입니다.',
    intro2: '요청을 한 번 적으면 고를 만한 시안 여러 개를 받고, 다른 프로그램 없이 고치고 내보내기까지 끝내는 것이 목표입니다.',
    note1: '지금 보시는 화면은 실제 앱이 아니라 디자인 확인용 목업(프로토타입)입니다.',
    note2: '단추와 데이터는 가짜이고 실제로 동작하지 않으며, 정해진 곳만 눌러집니다.',
    note3: '화면 구성과 흐름에 대한 의견을 듣고 싶습니다. 약 5~10분 걸립니다.',
    noteLang: '',
    how: '화면에서 안내한 곳을 누르면 다음 화면으로 넘어갑니다. 누를 곳에 마우스를 올리면 파란 점선이 보입니다. 찾기 어려우면 <b>다음</b> 단추나 키보드 화살표(← →)를 쓰셔도 됩니다.',
    privacy: '답변은 이 브라우저에만 임시로 저장되고, 이름이나 연락처는 묻지 않습니다.',
    band: '목업 시뮬레이션 — 실제 동작 아님',
    badge: '목업',
    hotHint: '여기를 눌러 보세요',
    busyTitle: '시안을 만드는 중입니다',
    busyNote: '가짜 진행(시뮬레이션)입니다. 잠시 뒤 자동으로 다음 화면으로 넘어갑니다.',
    prev: '이전',
    next: '다음',
    toFinal: '전체 질문으로',
    keys: '키보드 ← → 로도 넘길 수 있습니다.',
    finalTitle: '전체 질문',
    finished: '체험을 모두 마쳤습니다. 마지막으로 전체 인상을 알려 주세요.',
    copy: '답변 복사',
    save: '텍스트 파일로 저장',
    issue: 'GitHub 이슈로 보내기',
    issuePublic: '이슈는 누구나 볼 수 있게 공개됩니다.',
    manual: '아래 글을 직접 복사해 주세요.',
    altPrefix: '목업 화면: ',
    hotAria: '{l} 누르기, 다음 화면으로',
    scaleLo: '아주 어려움',
    scaleHi: '아주 쉬움',
    noAnswer: '(답 없음)',
    cutNote: '(글이 길어 여기서 잘렸습니다. 전체 답변을 복사해 두었으니 이 아래에 붙여 주세요.)',
    msgManual: '자동 복사가 막혀 있습니다. 아래 글을 직접 복사해 주세요.',
    msgCopied: '답변을 복사했습니다. 메일이나 메신저에 붙여 보내 주세요.',
    msgSaved: '텍스트 파일로 저장했습니다.',
    msgCut: '글이 길어 이슈에는 앞부분만 넣었습니다. 전체 답변을 복사했으니 이슈 본문 끝에 붙여 주세요.',
    msgIssue: '새 창에서 GitHub 이슈 작성 화면을 열었습니다. 내용을 확인하고 제출해 주세요.',
    msgNoStore: '이 브라우저에서는 답변을 임시 저장할 수 없습니다. 끝내기 전에 꼭 복사하거나 파일로 저장해 주세요.',
    home_title: '홈',
    home_label: '새 시안 만들기',
    home_lead: '새 시안을 만들려고 합니다. 오른쪽 위 ‘새 시안 만들기’를 눌러 보세요.',
    home_alt: '홈 화면. 위에 화면 메뉴, 가운데 작업 흐름 네 단계와 최근 프로젝트 세 개, 오른쪽 위에 새 시안 만들기 단추가 있습니다.',
    gen_title: '시안 생성',
    gen_label: '시안 만들기',
    gen_lead: '화면 크기(프리셋), 요청 글, 첨부 파일이 미리 채워져 있습니다. 왼쪽 아래 ‘시안 만들기’를 눌러 보세요.',
    gen_alt: '시안 생성 화면. 왼쪽에 프리셋, 프롬프트, 첨부 파일, 시안 수와 시안 만들기 단추가 있고 오른쪽에 템플릿 목록이 있습니다.',
    busy_title: '시안을 만드는 중',
    busy_label: '',
    busy_lead: 'AI가 시안을 만드는 동안 기다리는 화면입니다. 실제로는 보통 1분 안에 끝납니다.',
    busy_alt: '시안 생성 화면 오른쪽 위에 시안을 만드는 중이라는 제목, 진행 막대, 걸린 시간, 취소 단추가 보입니다.',
    pick_title: '시안 고르기',
    pick_label: 'A안',
    pick_lead: 'AI가 만든 시안 세 개가 나왔습니다. 편집할 시안으로 왼쪽 A안을 눌러 보세요.',
    pick_alt: '시안 비교 화면. 오른쪽에 A안, B안, C안 세 시안이 나란히 있고 각 시안 아래에 이름과 템플릿이 적혀 있습니다.',
    edit_title: 'AI 대화로 고치기',
    edit_label: '제목 더 크게',
    edit_lead: '고른 시안이 편집 화면에 열렸습니다. 왼쪽 아래 AI 대화에서 추천 요청 ‘제목 더 크게’를 눌러 보세요.',
    edit_alt: '편집 화면. 왼쪽 위에 요소 목록, 왼쪽 아래에 AI 대화와 추천 요청 단추, 가운데에 시안, 오른쪽에 선택한 요소의 속성이 있습니다.',
    edited_title: '고친 결과 보기',
    edited_label: '출력',
    edited_lead: 'AI가 제목 글자를 키웠습니다. 결과를 살펴본 뒤 오른쪽 위 ‘출력’을 눌러 보세요.',
    edited_alt: '편집 화면. AI 대화에 제목 글자 크기를 120px에서 144px로 키웠다는 답이 있고, 가운데 시안의 제목이 커져 선택되어 있습니다.',
    export_title: '출력',
    export_label: '내보내기',
    export_lead: '파일 형식과 저장 위치를 정하는 화면입니다. 오른쪽 아래 ‘내보내기’를 눌러 보세요.',
    export_alt: '출력 화면. 파일 형식과 크기 선택, 저장 폴더, 오른쪽 아래 내보내기 단추가 있습니다.',
    ai_title: '설정: AI 연결',
    ai_label: 'ChatGPT로 계속하기',
    ai_lead: '내보내기를 마쳤다고 보고, 마지막으로 앱이 쓸 AI 계정을 연결하는 설정 화면을 봅니다. ‘ChatGPT로 계속하기’를 눌러 보세요.',
    ai_alt: '설정 창의 AI 절. 구독으로 연결 목록에 Claude, ChatGPT, Codex, Antigravity가 순서대로 있고 각 줄에 상태와 로그인 단추가 있습니다.',
    what: '이 시안을 처음 봤을 때 무엇을 하는 화면 같았나요?',
    hard: '이 시안을 보니 헷갈리거나 찾기 어려워 보이는 곳이 있나요?',
    easy: '이 시안을 보니 이 화면은 얼마나 쉬워 보이나요?',
    busyWhat: '이 시안을 보니 기다리는 동안 무엇이 진행되는지 알 수 있을 것 같나요?',
    busyEasy: '이 기다리는 화면은 얼마나 편해 보이나요?',
    pickWhat: '이 시안을 보니 세 시안을 비교하고 고르기 쉬워 보이나요? 더 보고 싶은 정보가 있나요?',
    editedWhat: '이 시안을 보니 AI에게 말로 고쳐 달라고 하는 방식이 이해되나요? 직접 고치는 것과 비교해 어떨 것 같나요?',
    editedEasy: '이 시안을 보니 편집 화면은 얼마나 쉬워 보이나요?',
    final1: '이 시안을 보고 가장 좋았던 점은 무엇인가요?',
    final2: '이 시안에서 가장 불편해 보이거나 아쉬운 점은 무엇인가요?',
    final3: '이런 앱이 나오면 실제 업무에 쓰시겠어요? 이유도 알려 주세요.',
    final4: '이 앱을 누구에게 권하고 싶나요?',
    final5: '그 밖에 하고 싶은 말이 있으면 적어 주세요.',
  },
  en: {
    title: 'Try the popEditor screen mockups and share feedback',
    issueTitle: 'popEditor screen mockup feedback',
    langGroup: 'Language',
    h1: 'Look through the popEditor screen mockups and tell us what you think',
    intro1: 'popEditor is a PC app that has AI draft promotional materials such as in-store display screens and posters. You refine a draft by chatting or editing it directly, then export it as a PNG, JPG or PDF file.',
    intro2: 'The goal: describe what you need once, get several drafts to choose from, and finish editing and exporting without any other software.',
    note1: 'What you see here is not the real app. It is a design mockup (prototype).',
    note2: 'The buttons and data are fake and do nothing. Only the marked spots can be clicked.',
    note3: 'We would like your thoughts on the screen layout and flow. It takes about 5–10 minutes.',
    noteLang: 'The mockup screens are in Korean. This page explains each step in English.',
    how: 'Click the spot described in each step to go to the next screen. Hover over it to see a blue dashed outline. If you can’t find it, use the <b>Next</b> button or the arrow keys (← →).',
    privacy: 'Your answers are kept only in this browser for now. We don’t ask for your name or contact details.',
    band: 'Mockup simulation — not the real app',
    badge: 'Mockup',
    hotHint: 'Click here',
    busyTitle: 'Creating drafts',
    busyNote: 'This progress is simulated. The next screen opens automatically in a moment.',
    prev: 'Back',
    next: 'Next',
    toFinal: 'Go to final questions',
    keys: 'You can also use the ← → keys.',
    finalTitle: 'Final questions',
    finished: 'You have seen every screen. Last, please share your overall impressions.',
    copy: 'Copy answers',
    save: 'Save as text file',
    issue: 'Send as GitHub issue',
    issuePublic: 'Issues are public. Anyone can read them.',
    manual: 'Please copy the text below yourself.',
    altPrefix: 'Mockup screen: ',
    hotAria: 'Click {l} to go to the next screen',
    scaleLo: 'Very hard',
    scaleHi: 'Very easy',
    noAnswer: '(no answer)',
    cutNote: '(The text was too long and was cut here. Your full answers are copied, so please paste them below.)',
    msgManual: 'Automatic copy is blocked. Please copy the text below yourself.',
    msgCopied: 'Answers copied. Paste them into an email or chat message to send them.',
    msgSaved: 'Saved as a text file.',
    msgCut: 'The text was too long, so only the first part is in the issue. Your full answers are copied; paste them at the end of the issue.',
    msgIssue: 'The GitHub issue form opened in a new window. Check it and submit.',
    msgNoStore: 'This browser can’t keep your answers. Copy or save them before you leave.',
    home_title: 'Home',
    home_label: '‘새 시안 만들기’ (New draft)',
    home_lead: 'You want to make a new draft. Click ‘새 시안 만들기’ (New draft) at the top right.',
    home_alt: 'Home screen. A screen menu at the top, a four-step workflow and three recent projects in the middle, and the New draft button at the top right.',
    gen_title: 'Create drafts',
    gen_label: '‘시안 만들기’ (Create drafts)',
    gen_lead: 'The screen size (preset), request text and an attachment are already filled in. Click ‘시안 만들기’ (Create drafts) at the bottom left.',
    gen_alt: 'Create drafts screen. Preset, prompt, attachments, number of drafts and the Create drafts button on the left; a template list on the right.',
    busy_title: 'Creating drafts',
    busy_label: '',
    busy_lead: 'This is the waiting screen while AI creates drafts. In the real app it usually takes under a minute.',
    busy_alt: 'Create drafts screen with a “creating drafts” heading, a progress bar, elapsed time and a Cancel button at the top right.',
    pick_title: 'Pick a draft',
    pick_label: '‘A안’ (Draft A)',
    pick_lead: 'AI has made three drafts. Click Draft A (‘A안’) on the left to edit it.',
    pick_alt: 'Draft comparison screen. Drafts A, B and C side by side on the right, each with its name and template below.',
    edit_title: 'Edit by chatting with AI',
    edit_label: '‘제목 더 크게’ (Bigger title)',
    edit_lead: 'The draft you picked opened in the editor. In the AI chat at the bottom left, click the suggested request ‘제목 더 크게’ (Bigger title).',
    edit_alt: 'Editor screen. Element list at the top left, AI chat with suggested request buttons at the bottom left, the draft in the middle and the selected element’s properties on the right.',
    edited_title: 'Check the result',
    edited_label: '‘출력’ (Export)',
    edited_lead: 'AI made the title text bigger. Look over the result, then click ‘출력’ (Export) at the top right.',
    edited_alt: 'Editor screen. The AI chat says the title font size went from 120px to 144px, and the enlarged title is selected in the middle.',
    export_title: 'Export',
    export_label: '‘내보내기’ (Save file)',
    export_lead: 'Here you choose the file format and where to save it. Click ‘내보내기’ (Save file) at the bottom right.',
    export_alt: 'Export screen. File format and size options, a save folder, and the Save file button at the bottom right.',
    ai_title: 'Settings: AI connection',
    ai_label: '‘ChatGPT로 계속하기’ (Continue with ChatGPT)',
    ai_lead: 'Assume the export is done. Last, look at the settings screen where you connect the AI account the app uses. Click ‘ChatGPT로 계속하기’ (Continue with ChatGPT).',
    ai_alt: 'AI section of the Settings window. Claude, ChatGPT, Codex and Antigravity are listed under subscription connections, each row with a status and a sign-in button.',
    what: 'At first glance, what did this mockup screen seem to be for?',
    hard: 'Does anything in this mockup look confusing or hard to find?',
    easy: 'From this mockup, how easy does this screen look?',
    busyWhat: 'From this mockup, could you tell what is going on while you wait?',
    busyEasy: 'How comfortable does this waiting screen look?',
    pickWhat: 'From this mockup, do the three drafts look easy to compare and choose from? Is there anything else you would want to see?',
    editedWhat: 'From this mockup, does asking AI for changes in plain words make sense? How would it compare with editing directly?',
    editedEasy: 'From this mockup, how easy does the editor look?',
    final1: 'What did you like most about these mockups?',
    final2: 'What looked most inconvenient or lacking?',
    final3: 'Would you use an app like this at work? Please tell us why.',
    final4: 'Who would you recommend this app to?',
    final5: 'Anything else you’d like to say?',
  },
};
const SCALE = ['easy', 'busyEasy', 'editedEasy'];
const qs = (key, list) => list.map((k, i) => ({ k, id: `${key}_${i + 1}`, scale: SCALE.includes(k) }));
const base = ['what', 'hard', 'easy'];

// hot: 누를 곳 [왼쪽, 위, 너비, 높이], 화면 이미지(1280×800) 대비 %
const STEPS = [
  { key: 'home', hot: [89.6, 12, 8.53, 4], qs: base },
  { key: 'gen', hot: [18.96, 87.88, 7.21, 4], qs: base },
  { key: 'busy', busy: true, qs: ['busyWhat', 'busyEasy'] },
  { key: 'pick', hot: [28.75, 19.63, 18.13, 58.25], qs: ['pickWhat', 'hard', 'easy'] },
  { key: 'edit', hot: [1.25, 63.13, 6.09, 3.5], qs: [] },
  { key: 'edited', hot: [94.86, 9.94, 3.89, 4], qs: ['editedWhat', 'hard', 'editedEasy'] },
  { key: 'export', hot: [70.08, 90.88, 28.67, 4], qs: base },
  { key: 'ai', hot: [72.56, 52.44, 11.66, 4], qs: base },
].map(s => ({ ...s, qs: qs(s.key, s.qs) }));
const FINAL = qs('final', ['final1', 'final2', 'final3', 'final4', 'final5']);
const KEY = 'popeditor_feedback';
const ISSUE = 'https://github.com/gloriouslegacy/popEditor/issues/new';
const MAX_URL = 7000;

const store = (() => { try { localStorage.getItem(KEY); return localStorage; } catch { return null; } })();
// 저장값은 손으로 바뀌었거나 옛 형식일 수 있어 칸마다 검사하고, 어긋난 칸만 기본값으로 시작한다
function load() {
  let d;
  try { d = JSON.parse(store?.getItem(KEY) || '{}'); } catch { d = null; }
  const a = d?.a, okA = a && typeof a === 'object' && !Array.isArray(a) && Object.values(a).every(v => ['string', 'number'].includes(typeof v));
  return {
    a: okA ? Object.fromEntries(Object.entries(a).map(([k, v]) => [k, String(v)])) : {},
    step: Number.isInteger(d?.step) && d.step >= 0 && d.step < STEPS.length ? d.step : 0,
    ...(['ko', 'en'].includes(d?.lang) ? { lang: d.lang } : {}),
  };
}
const data = load();
const persist = () => { try { store?.setItem(KEY, JSON.stringify(data)); } catch { say(t('msgNoStore')); } };
let cur = 0, timer;
let lang = data.lang || ((navigator.language || '').toLowerCase().startsWith('ko') ? 'ko' : 'en');
const t = k => L[lang][k];
const st = (s, f) => t(`${s.key}_${f}`);

function field(q) {
  const v = data.a[q.id] || '';
  if (!q.scale) return `<div class="q"><label for="q_${q.id}">${t(q.k)}</label><textarea id="q_${q.id}" data-q="${q.id}">${esc(v)}</textarea></div>`;
  const opts = [1, 2, 3, 4, 5].map(n => `<label><input type="radio" name="q_${q.id}" value="${n}" data-q="${q.id}" ${v == n ? 'checked' : ''}>` +
    `${n}${n === 1 ? ` ${t('scaleLo')}` : n === 5 ? ` ${t('scaleHi')}` : ''}</label>`).join('');
  return `<fieldset class="q"><legend>${t(q.k)}</legend><div class="scale">${opts}</div></fieldset>`;
}
const esc = s => s.replace(/&/g, '&amp;').replace(/</g, '&lt;');

function go(n, moved = true) {
  clearTimeout(timer);
  const forward = n > cur;
  cur = Math.max(0, Math.min(STEPS.length - 1, n));
  const s = STEPS[cur], hot = $('hot'), busy = $('busy');
  $('stepNo').textContent = `${cur + 1} / ${STEPS.length}`;
  $('stepTitle').textContent = st(s, 'title');
  $('lead').textContent = st(s, 'lead');
  $('shot').src = `img/${s.key}.png`; $('shot').alt = t('altPrefix') + st(s, 'alt');
  hot.hidden = !s.hot;
  if (s.hot) {
    const [x, y, w, h] = s.hot;
    Object.assign(hot.style, { left: `${x + w / 2}%`, top: `${y + h / 2}%`, width: `${w}%`, height: `${h}%` });
    hot.classList.toggle('up', y > 70);
    hot.classList.toggle('l', x < 15);
    hot.classList.toggle('r', x + w > 85);
    hot.setAttribute('aria-label', t('hotAria').replace('{l}', st(s, 'label')));
  }
  busy.hidden = !(s.busy && forward);
  busy.classList.remove('run');
  if (!busy.hidden) { void busy.offsetWidth; busy.classList.add('run'); timer = setTimeout(() => go(cur + 1), 2500); }
  $('qs').hidden = !s.qs.length;
  $('qs').innerHTML = s.qs.map(field).join('');
  $('prev').disabled = cur === 0;
  $('next').firstElementChild.textContent = t(cur === STEPS.length - 1 ? 'toFinal' : 'next');
  data.step = cur; persist();
  if (moved) $('stepTitle').focus();
}
function finish() {
  $('finished').hidden = false;
  $('finalTitle').focus();
}
const forward = () => (cur === STEPS.length - 1 ? finish() : go(cur + 1));

function setLang(l) {
  lang = l;
  document.documentElement.lang = l;
  document.title = t('title');
  $('lang').setAttribute('aria-label', t('langGroup'));
  document.querySelectorAll('[data-lang]').forEach(b => b.setAttribute('aria-pressed', b.dataset.lang === l));
  document.querySelectorAll('[data-t]').forEach(e => { e.innerHTML = t(e.dataset.t); });
  $('noteLang').hidden = !t('noteLang');
  $('finalQs').innerHTML = FINAL.map(field).join('');
  $('manualBox').hidden = true;
  say(store ? '' : t('msgNoStore'));
}

// answeredOnly: 이슈 주소 길이 한도 때문에 답한 질문만 넣는다
function text(answeredOnly = false) {
  const block = (head, list) => {
    const rows = list.flatMap(q => {
      const v = (data.a[q.id] || '').trim();
      return v || !answeredOnly ? [`Q. ${t(q.k)}`, `A. ${v ? (q.scale ? `${v} / 5` : v) : t('noAnswer')}`] : [];
    });
    return rows.length ? [`[${head}]`, ...rows, ''] : [];
  };
  return [`lang: ${lang}`, t('issueTitle'), '',
    ...STEPS.flatMap((s, i) => block(`${i + 1}/${STEPS.length} ${st(s, 'title')}`, s.qs)),
    ...block(t('finalTitle'), FINAL)].join('\n');
}
const say = m => { $('msg').textContent = m; };
function copy(text, okMsg) {
  const manual = () => { $('manual').value = text; $('manualBox').hidden = false; say(t('msgManual')); };
  if (!navigator.clipboard) return manual();
  navigator.clipboard.writeText(text).then(() => { $('manualBox').hidden = true; say(okMsg); }, manual);
}
function issueUrl(body) {
  const url = b => `${ISSUE}?labels=feedback&title=${encodeURIComponent(t('issueTitle'))}&body=${encodeURIComponent(b)}`;
  if (url(body).length <= MAX_URL) return [url(body), false];
  const cut = `\n\n${t('cutNote')}`;
  // 코드포인트 단위로 잘라야 대리 쌍이 갈라져 encodeURIComponent 가 URIError 를 내지 않는다
  const cps = Array.from(body), head = n => cps.slice(0, n).join('') + cut;
  let lo = 0, hi = cps.length;
  while (lo < hi) { const mid = (lo + hi + 1) >> 1; if (url(head(mid)).length <= MAX_URL) lo = mid; else hi = mid - 1; }
  return [url(head(lo)), true];
}

document.addEventListener('input', ev => {
  const id = ev.target.dataset.q;
  if (id) { data.a[id] = ev.target.value; persist(); }
});
document.addEventListener('keydown', ev => {
  if (ev.altKey || ev.ctrlKey || ev.metaKey || ev.target.closest('textarea, input')) return;
  if (ev.key === 'ArrowLeft' && cur > 0) go(cur - 1);
  if (ev.key === 'ArrowRight') forward();
});
document.querySelectorAll('[data-lang]').forEach(b => {
  b.onclick = () => { data.lang = b.dataset.lang; setLang(data.lang); go(cur, false); };
});
$('hot').onclick = forward;
$('next').onclick = forward;
$('prev').onclick = () => go(cur - 1);
$('copy').onclick = () => copy(text(), t('msgCopied'));
$('save').onclick = () => {
  const a = document.createElement('a');
  a.href = URL.createObjectURL(new Blob([text()], { type: 'text/plain;charset=utf-8' }));
  a.download = `popeditor-feedback-${new Date().toISOString().slice(0, 10)}.txt`;
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 1000);
  say(t('msgSaved'));
};
$('issue').onclick = () => {
  const [url, cut] = issueUrl(text(true));
  if (cut) copy(text(), t('msgCut'));
  else say(t('msgIssue'));
  window.open(url, '_blank', 'noopener');
};
setLang(lang);
go(data.step, false);
