'use strict';

const byId = id => document.getElementById(id);
const studio = byId('studio');
const settings = byId('settings');
const card = byId('card');
const desktop = studio.querySelector('.desktop');
const workspace = byId('card-workspace');
const systemTheme = matchMedia('(prefers-color-scheme: dark)');
const reducedMotion = matchMedia('(prefers-reduced-motion: reduce)');
const positionPicker = byId('position-picker');
const send = byId('send');
const feedback = byId('annotation-status');
const fallback = byId('fallback');
const nativeSource = 'src/design.rs';
const tabs = ['general', 'appearance', 'special'].map(page => byId(`tab-${page}`));
const tabsStrip = settings.querySelector('.settings-tabs');
const tabsHighlight = tabsStrip.querySelector('.tabs-highlight');

const partNames = {
  settings: ['设置窗口', 'Settings window'],
  heading: ['通知设置标题', 'Notification settings title'],
  width: ['卡片宽度滑块', 'Card width slider'],
  duration: ['停留时长滑块', 'Display time slider'],
  opacity: ['背景不透明度滑块', 'Background opacity slider'],
  language: ['语言下拉框', 'Language menu'],
  theme: ['主题下拉框', 'Theme menu'],
  density: ['排版下拉框', 'Layout menu'],
  position: ['位置下拉框', 'Position menu'],
  status: ['通知状态提示', 'Notification status'],
  demo: ['样张测试', 'Test sample'],
  wechat: ['微信消息提醒', 'WeChat alerts'],
  access: ['通知访问按钮', 'Notification access button'],
  startup: ['开机自启按钮', 'Auto-start button'],
  system: ['系统通知设置按钮', 'Windows settings button'],
  display: ['通知显示器', 'Notification display'],
  updates: ['检查更新按钮', 'Check for updates button'],
  card: ['通知卡片', 'Notification card'],
  'card-title': ['通知卡片标题', 'Card title'],
  'card-body': ['通知卡片正文', 'Card text'],
};

const previewCopy = {
  title: ['GMsg 界面设计预览', 'GMsg design preview'],
  original: ['看原版截图', 'View original screenshots'],
  preview: ['界面预览', 'Interface preview'],
  titleBar: ['Windows 标题栏', 'Windows title bar'],
  tabs: ['设置分类', 'Settings tabs'],
  sampleArea: ['通知样张区域', 'Sample notification area'],
  card: partNames.card,
  scenario: ['设置状态', 'Preview state'],
  previewDisplay: ['模拟显示器', 'Simulated display'],
  singleDisplay: ['单屏', 'Single display'],
  dualDisplay: ['双屏', 'Dual displays'],
  portable: ['便携预览', 'Portable preview'],
  connected: ['已连接', 'Connected'],
  consent: ['等你授权', 'Access needed'],
  waiting: ['等待 Windows', 'Waiting for Windows'],
  denied: ['权限被拒', 'Access denied'],
  retry: ['连接失败', 'Connection failed'],
  annotation: ['纯文字批注', 'Text-only comment'],
  copyable: ['可复制的纯文字批注', 'Copyable text-only comment'],
  loading: ['正在读取 GMsg 源码编译结果…', 'Loading the GMsg build…'],
  ready: ['已同步到最新编译的 GMsg', 'Synced with the latest GMsg build'],
  building: ['正在编译 GMsg…', 'Building GMsg…'],
  oldBuild: ['编译失败。这里仍显示上一次编译成功的版本。', 'Build failed. Showing the last successful build.'],
  error: ['GMsg 编译失败，请查看预览服务的输出。', 'GMsg failed to build. Check the preview server output.'],
  offline: ['连接不到 GMsg 设计预览服务。', 'Could not connect to the GMsg preview server.'],
};

const sliders = [
  ['width', 'WIDTH', value => `${value} DIP`],
  ['duration', 'DURATION', amount => `${(amount / 10).toFixed(1)} ${value('SECONDS_UNIT')}`],
  ['opacity', 'OPACITY', value => `${value}%`],
];
const scenarios = {
  portable: ['PREVIEW_STATUS'], connected: ['CONNECTED_STATUS'],
  consent: ['CONSENT_STATUS', 'CONSENT_BUTTON'], waiting: ['WAITING_STATUS'],
  denied: ['DENIED_STATUS', 'DENIED_BUTTON'], retry: ['RETRY_STATUS', 'RETRY_BUTTON'],
};
const runtimeValues = new Map();
let model;
let revision;
let startupOn = false;
let wechatAlerts = false;
let wechatSample = false;
let theme = '0';
let density = '1';
let activeTab = tabs[0];
let hideBody = false;
let sound = '0';
let activePage;
let updateTimer;
let language = 'zh';
try {
  if (localStorage.getItem('gmsg-preview-language') === 'en') language = 'en';
} catch {
  // The preview can still switch languages when browser storage is unavailable.
}
let buildStatus = 'loading';
let buildVersion = '';

let selectedPart;
let selectedDisplay;
let selectedPosition = '0';
let customPoint;
let previewPoint;
let positionTrigger;
const customPosition = '4';
const value = key => model[key] ?? model[language][key];
const translate = pair => pair[language === 'en' ? 1 : 0];
const copy = key => translate(previewCopy[key]);

function renderBuildStatus() {
  byId('build-status').textContent = buildStatus === 'ready'
    ? `${copy('ready')} ${buildVersion}`
    : copy(buildStatus);
}

function renderPreviewText() {
  document.documentElement.lang = language === 'en' ? 'en' : 'zh-CN';
  document.title = copy('title');
  document.querySelectorAll('[data-copy]').forEach(element => {
    element.textContent = copy(element.dataset.copy);
  });
  document.querySelectorAll('[data-copy-label]').forEach(element => {
    element.setAttribute('aria-label', copy(element.dataset.copyLabel));
  });
  renderBuildStatus();
}

function setBounds(element, bounds) {
  for (const [index, property] of ['left', 'top', 'width', 'height'].entries()) {
    element.style[property] = `${bounds[index] * 100 / value('WINDOW_WIDTH')}cqw`;
  }
}

function offset([left, top, width, height], x, y) {
  return [left + x, top + y, width, height];
}

function setOptions(select, labels, selected) {
  select.replaceChildren(...labels.map((label, index) => new Option(label, String(index))));
  select.value = selected;
}

function renderTheme() {
  const scheme = theme === '1' ? 'light' :
    theme === '2' || systemTheme.matches ? 'dark' : 'light';
  studio.dataset.theme = scheme;
  for (const [key, color] of Object.entries(value(scheme))) {
    studio.style.setProperty(`--${key.replaceAll('_', '-')}`, color);
  }
}

function renderSlider(id, format) {
  const input = byId(`${id}-slider`);
  const progress = (input.valueAsNumber - Number(input.min)) / (Number(input.max) - Number(input.min));
  input.style.setProperty('--slider-progress', `${progress * 100}%`);
  byId(`${id}-value`).textContent = format(input.valueAsNumber);
}

function renderSettings() {
  studio.style.setProperty('--windows-text-face', JSON.stringify(value('UI_TEXT_FACE')));
  studio.style.setProperty('--windows-display-face', JSON.stringify(value('UI_DISPLAY_FACE')));
  const width = value('WINDOW_WIDTH');
  studio.style.setProperty('--window-width', `${width}px`);
  for (const key of ['WINDOW_HEIGHT', 'SETTINGS_FONT', 'WECHAT_LABEL_FONT', 'VALUE_FONT', 'HEADING_FONT', 'TAB_INSET', 'ROW_RADIUS', 'LIST_PADDING', 'SIDEBAR_WIDTH']) {
    studio.style.setProperty(`--${key.toLowerCase().replaceAll('_', '-')}`, `${value(key) * 100 / width}cqw`);
  }
  studio.style.setProperty('--hover-duration', `${value('HOVER_MS')}ms`);
  setBounds(settings.querySelector('.heading-icon'), value('HEADING_ICON_RECT'));
  setBounds(byId('heading'), value('HEADING_RECT'));
  const sampleTest = byId('demo');
  setBounds(sampleTest, value(sampleTest.dataset.bounds));
  sampleTest.firstElementChild.textContent = value('SAMPLE_TEST_LABEL');
  const tabLabels = ['GENERAL_LABEL', 'APPEARANCE_LABEL', 'GMSG_LABEL'];
  const [x, y, tabWidth, tabHeight] = value('TAB_RECT');
  setBounds(tabsStrip, [x, y, tabWidth, 2 * value('TAB_STEP') + tabHeight]);
  tabsHighlight.style.width = `${(tabWidth - 2 * value('TAB_INSET')) * 100 / width}cqw`;
  tabsHighlight.style.height = `${(tabHeight - 2 * value('TAB_INSET')) * 100 / width}cqw`;
  tabsHighlight.style.setProperty('--page-duration', `${value('PAGE_ANIMATION_MS')}ms`);
  tabs.forEach((tab, index) => {
    setBounds(tab, [0, index * value('TAB_STEP'), tabWidth, tabHeight]);
    tab.textContent = value(tabLabels[index]);
  });
  byId('heading').textContent = activeTab.textContent;
  positionPicker.firstElementChild.textContent = value('POSITION_PICK_HINT');
  const version = settings.querySelector('.version');
  setBounds(version, value('VERSION_RECT'));
  version.textContent = `v${model.version}`;
  renderTheme();
  if (activePage) renderPageControls();
  else mountPage(activeTab);
}

function layoutPageRows() {
  const rowBounds = value('ROW_RECT');
  const general = activeTab === tabs[0];
  const access = general && scenarios[byId('scenario').value][1];
  const custom = selectedPosition === customPosition;
  const pitch = rowBounds[3] + value('ROW_GAP');
  let last = 0;
  for (const row of activePage.querySelectorAll('[data-row]')) {
    const index = value(row.dataset.row);
    const position = index - Number(general && !access && index > value('ACCESS_ROW')) -
      Number(general && !custom && index > value('REPOSITION_ROW'));
    setBounds(row, offset(rowBounds, 0, position * pitch));
    if (row.id !== 'reposition-row' || custom) last = Math.max(last, position);
  }
  const padding = value('LIST_PADDING');
  const width = value('WINDOW_WIDTH');
  const [left, top, rowWidth, rowHeight] = rowBounds;
  for (const [key, size] of Object.entries({
    left: left - padding,
    top: top - padding,
    width: rowWidth + 2 * padding,
    height: last * pitch + rowHeight + 2 * padding,
  })) {
    activePage.style.setProperty(`--list-${key}`, `${100 * size / width}cqw`);
  }
}

function renderPageControls() {
  layoutPageRows();
  for (const control of activePage.querySelectorAll('[data-bounds]')) {
    setBounds(control, value(control.dataset.bounds));
  }
  for (const label of activePage.querySelectorAll('[data-text]')) {
    label.textContent = value(label.dataset.text);
  }
  for (const [id, name, format] of sliders) {
    const slider = byId(`${id}-slider`);
    if (!slider) continue;
    slider.min = value(`MIN_${name}`);
    slider.max = value(`MAX_${name}`);
    slider.value = runtimeValues.get(id) ?? value(`DEFAULT_${name}`);
    renderSlider(id, format);
  }
  if (activeTab === tabs[0]) renderGeneral();
  if (activeTab === tabs[1]) renderAppearance();
  if (activeTab === tabs[2]) renderWechatSwitch();
}

function renderAppearance() {
  const choices = [
    ['theme', ['THEME_SYSTEM', 'THEME_LIGHT', 'THEME_DARK'], theme],
    ['density', ['DOUBLE_LABEL', 'SINGLE_LABEL'], density],
  ];
  for (const [id, labels, selected] of choices) setOptions(byId(id), labels.map(value), selected);
}

function renderGeneral() {
  setOptions(byId('language'), ['CHINESE_LABEL', 'ENGLISH_LABEL'].map(value), language === 'en' ? '1' : '0');
  setOptions(byId('position'), ['BOTTOM_RIGHT', 'BOTTOM_LEFT', 'TOP_RIGHT', 'TOP_LEFT', 'CUSTOM_LABEL'].map(value), selectedPosition);
  byId('reposition-row').hidden = selectedPosition !== customPosition;

  const scenario = byId('scenario').value;
  const [status, access] = scenarios[scenario];
  settings.dataset.status = scenario;
  byId('native-status').textContent = value(status);
  byId('access-row').hidden = !access;
  byId('access').hidden = !access;
  byId('access').textContent = access ? value(access) : '';
  const updates = byId('updates');
  setBounds(updates, value('UPDATE_RECT'));
  updates.firstElementChild.textContent = value(updateTimer ? 'UPDATES_OPENING' : 'UPDATES_LABEL');
  const startup = byId('startup');
  const portable = scenario === 'portable';
  const startupText = value(portable ? 'STARTUP_UNAVAILABLE' : startupOn ? 'STARTUP_ON' : 'STARTUP_OFF');
  byId('startup-state').textContent = startupText;
  startup.setAttribute('aria-label', `${value('STARTUP_LABEL')} (${startupText})`);
  startup.setAttribute('aria-disabled', portable);
  startup.setAttribute('aria-checked', !portable && startupOn);
  startup.classList.toggle('on', !portable && startupOn);
  byId('hide-body').setAttribute('aria-checked', hideBody);
  byId('hide-body').setAttribute('aria-label', value('HIDE_BODY_LABEL'));
  byId('hide-body').classList.toggle('on', hideBody);
  byId('hide-body-state').textContent = value(hideBody ? 'STARTUP_ON' : 'STARTUP_OFF');
  setOptions(byId('sound'), ['THEME_SYSTEM', 'SOUND_OFF'].map(value), sound);
  renderDisplayOptions();
}

function dualDisplays() {
  return byId('preview-display').value === 'dual';
}

function renderDisplayOptions() {
  const select = byId('notification-display');
  if (!select) return;
  const displays = dualDisplays() ? ['1', '2'] : ['1'];
  select.replaceChildren(...displays.map(number => new Option(`${value('DISPLAY_NAME')} ${number}`, number)));
  select.value = dualDisplays() ? selectedDisplay : displays[0];
}

function renderWechatSwitch() {
  const button = byId('wechat-alerts');
  button.setAttribute('aria-label', value('WECHAT_ALERTS_LABEL'));
  button.setAttribute('aria-checked', wechatAlerts);
  button.classList.toggle('on', wechatAlerts);
  byId('wechat-state').textContent = value(wechatAlerts ? 'STARTUP_ON' : 'STARTUP_OFF');
}

function renderCard() {
  const single = density === '1';
  const opacity = runtimeValues.get('opacity') ?? value('DEFAULT_OPACITY');
  const variant = single ? 'SINGLE' : 'DOUBLE';
  const height = value(`${variant}_HEIGHT`);
  card.style.width = `${runtimeValues.get('width') ?? value('DEFAULT_WIDTH')}px`;
  card.style.height = `${height}px`;
  card.style.borderRadius = `${single ? height / 2 : value('DOUBLE_RADIUS')}px`;
  card.style.setProperty('--card-opacity', `${opacity}%`);
  studio.style.setProperty('--card-margin', `${value('CARD_MARGIN')}px`);
  card.classList.toggle('double', !single);
  card.classList.toggle('low-opacity', opacity < 80);
  byId('card-title').style.fontSize = `${value(`${variant}_TITLE_FONT`)}px`;
  byId('card-body').style.fontSize = `${value(`${variant}_BODY_FONT`)}px`;
  byId('card-title').textContent = wechatSample ? (single ? value('WECHAT_SAMPLE_SENDER')
    : `${value('WECHAT_NAME')} · ${value('WECHAT_SAMPLE_SENDER')}`)
    : single ? value('SAMPLE_TITLE') : `${value('SAMPLE_APP')} · ${value('SAMPLE_TITLE')}`;
  byId('card-body').textContent = value(wechatSample ? 'WECHAT_SAMPLE_BODY' : 'SAMPLE_BODY');
  if (hideBody) {
    byId('card-title').textContent = value(wechatSample ? 'WECHAT_NAME' : 'SAMPLE_APP');
    byId('card-body').textContent = value('HIDDEN_BODY');
  }
  placeCard();
}

function placeCard() {
  const saved = selectedPosition === customPosition ? customPoint : undefined;
  const point = previewPoint ?? saved;
  const display = dualDisplays() ? selectedDisplay : '';
  if (display) workspace.dataset.display = display;
  else delete workspace.dataset.display;
  desktop.classList.toggle('custom-position', Boolean(point));
  desktop.classList.toggle('picking-position', Boolean(previewPoint));
  const reposition = byId('reposition-row');
  if (reposition && reposition.hidden === Boolean(saved)) {
    reposition.hidden = !saved;
    layoutPageRows();
  }
  card.dataset.position = point ? customPosition : selectedPosition;
  if (point) {
    const width = display ? workspace.clientWidth / 2 : workspace.clientWidth;
    const left = display === '2' ? width : 0;
    const x = left + point.x * width - card.offsetWidth / 2;
    const y = point.y * workspace.clientHeight - card.offsetHeight / 2;
    card.style.left = `${Math.max(left, Math.min(x, left + width - card.offsetWidth))}px`;
    card.style.top = `${Math.max(0, Math.min(y, workspace.clientHeight - card.offsetHeight))}px`;
  } else {
    card.style.removeProperty('left');
    card.style.removeProperty('top');
  }
}

function selectPart(target) {
  if (selectedPart === target) return;
  selectedPart?.classList.remove('selected');
  selectedPart = target;
  selectedPart?.classList.add('selected');
  send.disabled = !selectedPart;
  feedback.textContent = '';
  fallback.hidden = true;
}

function mountPage(tab) {
  const next = tabs.indexOf(tab);
  if (activePage && tab === activeTab) return;
  if (activePage?.contains(selectedPart)) selectPart(null);
  if (positionTrigger) endPositionSelection();
  clearTimeout(updateTimer);
  updateTimer = undefined;
  activeTab = tab;
  const page = tab.getAttribute('aria-controls');
  const nextPage = byId(page.replace('page-', 'template-')).content.firstElementChild.cloneNode(true);
  if (activePage) activePage.replaceWith(nextPage);
  else settings.insertBefore(nextPage, settings.querySelector('.version'));
  activePage = nextPage;
  for (const item of tabs) {
    const selected = item === tab;
    item.setAttribute('aria-selected', selected);
    item.tabIndex = selected ? 0 : -1;
  }
  const position = next * value('TAB_STEP') * 100 / value('WINDOW_WIDTH');
  tabsHighlight.style.transform = `translateY(${position}cqw)`;
  byId('heading').textContent = tab.textContent;
  renderPageControls();
}

tabs.forEach((tab, index) => {
  tab.addEventListener('click', () => mountPage(tab));
  tab.addEventListener('keydown', event => {
    const destination = {
      ArrowUp: (index + tabs.length - 1) % tabs.length,
      ArrowDown: (index + 1) % tabs.length,
      Home: 0,
      End: tabs.length - 1,
    }[event.key];
    if (destination === undefined) return;
    event.preventDefault();
    mountPage(tabs[destination]);
    tabs[destination].focus();
  });
});

for (const eventType of ['click', 'focusin']) {
  desktop.addEventListener(eventType, event => {
    if (event.target.closest('[role="tab"]')) return;
    const part = event.target.closest('[data-part]');
    if (part) selectPart(part);
  });
}

settings.addEventListener('input', ({ target: input }) => {
  const slider = sliders.find(([id]) => input.id === `${id}-slider`);
  if (slider) {
    const [id, , format] = slider;
    runtimeValues.set(id, input.valueAsNumber);
    renderSlider(id, format);
    renderCard();
  }
});
function setLanguage(option) {
  language = option === '1' ? 'en' : 'zh';
  try {
    localStorage.setItem('gmsg-preview-language', language);
  } catch {
    // The selection still applies to the open preview.
  }
  renderPreviewText();
  renderSettings();
  renderCard();
  feedback.textContent = '';
  fallback.hidden = true;
}
settings.addEventListener('change', ({ target }) => {
  switch (target.id) {
    case 'density':
      density = target.value;
      renderCard();
      break;
    case 'theme':
      theme = target.value;
      renderTheme();
      break;
    case 'sound':
      sound = target.value;
      break;
    case 'language':
      setLanguage(target.value);
      break;
    case 'notification-display':
      if (dualDisplays()) selectedDisplay = target.value;
      placeCard();
      break;
    case 'position':
      if (target.value === customPosition) {
        target.value = selectedPosition;
        startPositionSelection(target);
      } else {
        selectedPosition = target.value;
        layoutPageRows();
        renderCard();
      }
      break;
  }
});
systemTheme.addEventListener('change', () => {
  if (model) renderTheme();
});

function startPositionSelection(trigger) {
  const bounds = card.getBoundingClientRect();
  previewPoint = pointOnDesktop(bounds.left + bounds.width / 2, bounds.top + bounds.height / 2);
  positionTrigger = trigger;
  positionPicker.hidden = false;
  placeCard();
  positionPicker.focus({ preventScroll: true });
}

function endPositionSelection() {
  previewPoint = undefined;
  positionPicker.hidden = true;
  placeCard();
  const target = positionTrigger && !positionTrigger.hidden ? positionTrigger : byId('position') ?? activeTab;
  target.focus({ preventScroll: true });
  positionTrigger = undefined;
}

function pointOnDesktop(x, y) {
  const bounds = desktop.getBoundingClientRect();
  const width = dualDisplays() ? bounds.width / 2 : bounds.width;
  const left = dualDisplays() && selectedDisplay === '2' ? bounds.left + width : bounds.left;
  return { x: (x - left) / width, y: (y - bounds.top) / bounds.height };
}

positionPicker.addEventListener('pointermove', event => {
  previewPoint = pointOnDesktop(event.clientX, event.clientY);
  placeCard();
});
positionPicker.addEventListener('click', event => {
  customPoint = event.detail === 0 ? previewPoint : pointOnDesktop(event.clientX, event.clientY);
  selectedPosition = customPosition;
  byId('position').value = customPosition;
  layoutPageRows();
  endPositionSelection();
});
positionPicker.addEventListener('keydown', event => {
  if (event.key === 'Escape') {
    event.preventDefault();
    endPositionSelection();
  }
});
positionPicker.addEventListener('contextmenu', event => {
  event.preventDefault();
  endPositionSelection();
});
new ResizeObserver(() => {
  if (model && (previewPoint || selectedPosition === customPosition)) placeCard();
}).observe(desktop);
byId('scenario').addEventListener('change', () => {
  if (activeTab === tabs[0]) {
    layoutPageRows();
    renderGeneral();
  } else {
    mountPage(tabs[0]);
  }
  if (selectedPart?.hidden) selectPart(byId('native-status'));
});
byId('preview-display').addEventListener('change', () => {
  if (!model) return;
  renderDisplayOptions();
  placeCard();
});
settings.addEventListener('click', ({ target }) => {
  const button = target.closest('button');
  switch (button?.id) {
    case 'reposition':
      startPositionSelection(button);
      break;
    case 'startup':
      if (byId('scenario').value !== 'portable') {
        startupOn = !startupOn;
        renderGeneral();
      }
      break;
    case 'hide-body':
      hideBody = !hideBody;
      renderGeneral();
      renderCard();
      break;
    case 'demo':
      showSample(false);
      break;
    case 'wechat-alerts':
      wechatAlerts = !wechatAlerts;
      renderWechatSwitch();
      showSample(wechatAlerts);
      break;
    case 'updates':
      if (!updateTimer) showUpdateFeedback(button);
      break;
  }
});
function showSample(wechat) {
  wechatSample = wechat;
  renderCard();
  if (!reducedMotion.matches) card.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 160 });
}
function showUpdateFeedback(button) {
  const caption = button.firstElementChild;
  const changeLabel = label => {
    if (reducedMotion.matches) {
      caption.textContent = value(label);
      return;
    }
    const duration = value('UPDATE_FADE_HALF_MS');
    caption.animate([{ opacity: 1 }, { opacity: 0 }], { duration }).onfinish = () => {
      if (!caption.isConnected) return;
      caption.textContent = value(label);
      caption.animate([{ opacity: 0 }, { opacity: 1 }], { duration });
    };
  };
  changeLabel('UPDATES_OPENING');
  updateTimer = setTimeout(() => {
    changeLabel('UPDATES_LABEL');
    updateTimer = undefined;
  }, value('UPDATE_FEEDBACK_MS') - (reducedMotion.matches ? 0 : value('UPDATE_FADE_HALF_MS')));
}
function previewValue(part) {
  const slider = sliders.find(([id]) => id === part);
  if (slider) {
    const [id, name, format] = slider;
    const current = Number(byId(id + '-slider').value);
    const defaultValue = format(value('DEFAULT_' + name));
    return language === 'en'
      ? ` Preview: ${format(current)}. Default: ${defaultValue}.`
      : `当前预览 ${format(current)}，源码默认 ${defaultValue}。`;
  }
  if (['language', 'theme', 'density', 'position', 'display'].includes(part)) {
    const selected = byId(part === 'display' ? 'notification-display' : part).selectedOptions[0].textContent;
    return language === 'en' ? ` Selected: ${selected}.` : `当前选项为「${selected}」。`;
  }
  return '';
}

send.addEventListener('click', async () => {
  if (!selectedPart) return;
  const part = selectedPart.dataset.part;
  const name = translate(partNames[part]);
  const initialComment = language === 'en' ? `I'd like to change the GMsg ${name}.` : `我想修改 GMsg 的「${name}」。`;
  const preview = previewValue(part);
  const annotation = document.oai?.annotation;
  if (typeof annotation?.request === 'function') {
    try {
      const result = annotation.request(selectedPart, {
        omitScreenshot: true,
        initialComment,
        metadata: { component: name, source: nativeSource, preview },
      });
      if (result?.accepted) {
        feedback.textContent = translate(['请写下改法，再随聊天发出。', 'Describe the change, then send it in the chat.']);
        return;
      }
    } catch {
      // Browser permissions can prevent an annotation request.
    }
  }
  fallback.value = initialComment + preview;
  try {
    await navigator.clipboard.writeText(fallback.value);
    feedback.textContent = translate(['已复制。粘贴到聊天后写下改法。', 'Copied. Paste it into the chat and describe your change.']);
  } catch {
    fallback.hidden = false;
    fallback.focus();
    fallback.select();
    feedback.textContent = translate(['按 Ctrl+C 复制部件名。', 'Press Ctrl+C to copy the component name.']);
  }
});

async function refreshSource() {
  try {
    const response = await fetch('/design-model.json', { cache: 'no-store' });
    if (!response.ok) throw new Error('Design server unavailable');
    const snapshot = await response.json();
    if (snapshot.values && snapshot.revision !== revision) {
      model = snapshot.values;
      selectedDisplay ??= String(value('DEFAULT_DISPLAY') ?? 1);
      revision = snapshot.revision;
      studio.hidden = false;
      renderSettings();
      renderCard();
    }
    buildStatus = {
      ready: 'ready',
      building: 'building',
      error: model ? 'oldBuild' : 'error',
    }[snapshot.status] ?? 'loading';
    buildVersion = snapshot.values?.version ?? '';
  } catch {
    buildStatus = 'offline';
  } finally {
    renderBuildStatus();
    setTimeout(refreshSource, 1500);
  }
}

renderPreviewText();
refreshSource();
