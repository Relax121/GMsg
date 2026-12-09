'use strict';

const byId = id => document.getElementById(id);
const studio = byId('studio');
const settings = byId('settings');
const card = byId('card');
const desktop = studio.querySelector('.desktop');
const workspace = byId('card-workspace');
const languageMenu = byId('language');
const themeMenu = byId('theme');
const systemTheme = matchMedia('(prefers-color-scheme: dark)');
const positionMenu = byId('position');
const positionPicker = byId('position-picker');
const reposition = byId('reposition');
const send = byId('send');
const feedback = byId('annotation-status');
const fallback = byId('fallback');
const nativeSource = 'src/design.rs';
const tabs = ['general', 'appearance', 'special'].map(page => byId(`tab-${page}`));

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
  demo: ['发送样张按钮', 'Send sample button'],
  access: ['通知访问按钮', 'Notification access button'],
  startup: ['开机自启按钮', 'Auto-start button'],
  system: ['系统通知设置按钮', 'Windows settings button'],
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
let language = 'zh';
try {
  if (localStorage.getItem('gmsg-preview-language') === 'en') language = 'en';
} catch {
  // The preview can still switch languages when browser storage is unavailable.
}
let buildStatus = 'loading';
let buildVersion = '';

let selectedPart;
let selectedPosition = '0';
let customPoint;
let previewPoint;
let positionTrigger;
const customPosition = '5';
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

function setOptions(select, labels) {
  const current = Number(select.value);
  select.replaceChildren(...labels.map((label, index) => new Option(label, String(index))));
  select.selectedIndex = Math.min(current, labels.length - 1);
}

function renderTheme() {
  const scheme = themeMenu.value === '1' ? 'light' :
    themeMenu.value === '2' || systemTheme.matches ? 'dark' : 'light';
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
  for (const key of ['WINDOW_HEIGHT', 'SETTINGS_FONT', 'VALUE_FONT', 'HEADING_FONT', 'HEADING_BAND_HEIGHT']) {
    studio.style.setProperty(`--${key.toLowerCase().replaceAll('_', '-')}`, `${value(key) * 100 / width}cqw`);
  }
  setBounds(settings.querySelector('.heading-icon'), value('HEADING_ICON_RECT'));
  setBounds(byId('heading'), value('HEADING_RECT'));
  byId('heading').textContent = value('HEADING');
  const tabLabels = ['GENERAL_LABEL', 'APPEARANCE_LABEL', 'GMSG_LABEL'];
  tabs.forEach((tab, index) => {
    setBounds(tab, offset(value('TAB_RECT'), index * value('TAB_STEP'), 0));
    tab.textContent = value(tabLabels[index]);
  });

  sliders.forEach(([id, name, format], index) => {
    const [x, y, w, h] = value(id === 'duration' ? 'DURATION_TILE_RECT' : 'TILE_RECT');
    const tile = byId(`${id}-tile`);
    const slider = byId(`${id}-slider`);
    const label = byId(`${id}-label`);
    const output = byId(`${id}-value`);
    setBounds(tile, [x + (index === 2 ? value('TILE_STEP') : 0), y, w, h]);
    setBounds(label, value('TILE_LABEL_RECT'));
    setBounds(output, value('TILE_VALUE_RECT'));
    setBounds(slider, value(id === 'duration' ? 'DURATION_TRACK_RECT' : 'TILE_TRACK_RECT'));
    slider.min = value(`MIN_${name}`);
    slider.max = value(`MAX_${name}`);
    slider.value = runtimeValues.get(id) ?? value(`DEFAULT_${name}`);
    label.textContent = value(`${name}_LABEL`);
    renderSlider(id, format);
  });

  setBounds(byId('choice-surface'), value('CHOICE_GROUP_RECT'));
  for (const [id, label] of [['app', 'APP'], ['notification', 'NOTIFICATION'], ['sample', 'SAMPLE']]) {
    setBounds(byId(`${id}-surface`), value(`${label}_SECTION_RECT`));
    const heading = byId(`${id}-heading`);
    setBounds(heading, value(`${label}_HEADING_RECT`));
    heading.textContent = value(`${label}_SECTION_LABEL`);
  }
  setBounds(settings.querySelector('.divider'), value('DIVIDER_RECT'));
  setBounds(settings.querySelector('.status-dot'), value('STATUS_DOT_RECT'));
  for (const [index, id] of ['theme', 'density', 'position'].entries()) {
    const left = index * value('CHOICE_STEP');
    const selection = offset(value('SELECT_RECT'), left, 0);
    selection[3] = value('SELECT_ROW_HEIGHT') + 5;
    setBounds(byId(id), selection);
    setBounds(byId(`${id}-label`), offset(value('CHOICE_LABEL_RECT'), left, 0));
    byId(`${id}-label`).textContent = value(`${id.toUpperCase()}_LABEL`);
  }
  setOptions(themeMenu, ['THEME_SYSTEM', 'THEME_LIGHT', 'THEME_DARK'].map(value));
  renderTheme();
  setOptions(byId('density'), [value('DOUBLE_LABEL'), value('SINGLE_LABEL')]);
  setOptions(positionMenu, ['BOTTOM_RIGHT', 'BOTTOM_LEFT', 'TOP_RIGHT', 'TOP_LEFT', 'TOP_CENTER', 'CUSTOM_LABEL'].map(value));
  const languageSelection = value('LANGUAGE_SELECT_RECT').slice();
  languageSelection[3] = value('SELECT_ROW_HEIGHT') + 5;
  setBounds(languageMenu, languageSelection);
  setBounds(byId('language-label'), value('LANGUAGE_LABEL_RECT'));
  byId('language-label').textContent = value('LANGUAGE_LABEL');
  setOptions(languageMenu, ['CHINESE_LABEL', 'ENGLISH_LABEL'].map(value));
  languageMenu.value = language === 'en' ? '1' : '0';
  setBounds(reposition, value('REPOSITION_RECT'));
  reposition.textContent = value('REPOSITION_LABEL');
  positionPicker.firstElementChild.textContent = value('POSITION_PICK_HINT');

  const scenario = byId('scenario').value;
  const [status, access] = scenarios[scenario];
  settings.dataset.status = scenario;
  setBounds(byId('native-status'), value('STATUS_RECT'));
  byId('native-status').textContent = value(status);
  setBounds(byId('access'), value('ACCESS_RECT'));
  byId('access').hidden = !access;
  byId('access').textContent = access ? value(access) : '';
  for (const [id, name] of [['demo', 'DEMO'], ['system', 'SYSTEM_NOTIFICATIONS'], ['updates', 'UPDATES']]) {
    setBounds(byId(id), value(`${name}_RECT`));
    byId(id).textContent = value(`${name}_LABEL`);
  }
  const startup = byId('startup');
  setBounds(startup, value('STARTUP_RECT'));
  const startupState = document.createElement('small');
  const startupText = scenario === 'portable' ? 'STARTUP_UNAVAILABLE' : startupOn ? 'STARTUP_ON' : 'STARTUP_OFF';
  startupState.textContent = value(startupText);
  startup.classList.toggle('on', scenario !== 'portable' && startupOn);
  startup.replaceChildren(value('STARTUP_LABEL'), startupState);
  const version = settings.querySelector('.version');
  setBounds(version, value('VERSION_RECT'));
  version.textContent = `v${model.version}`;
}

function renderCard() {
  const single = byId('density').value === '1';
  const opacity = Number(byId('opacity-slider').value);
  const variant = single ? 'SINGLE' : 'DOUBLE';
  const height = value(`${variant}_HEIGHT`);
  card.style.width = `${byId('width-slider').value}px`;
  card.style.height = `${height}px`;
  card.style.borderRadius = `${single ? height / 2 : value('DOUBLE_RADIUS')}px`;
  card.style.setProperty('--card-opacity', `${opacity}%`);
  studio.style.setProperty('--card-margin', `${value('CARD_MARGIN')}px`);
  card.classList.toggle('double', !single);
  card.classList.toggle('low-opacity', opacity < 80);
  byId('card-title').style.fontSize = `${value(`${variant}_TITLE_FONT`)}px`;
  byId('card-body').style.fontSize = `${value(`${variant}_BODY_FONT`)}px`;
  byId('card-title').textContent = single ? value('SAMPLE_TITLE') : `${value('SAMPLE_APP')} · ${value('SAMPLE_TITLE')}`;
  byId('card-body').textContent = value('SAMPLE_BODY');
  placeCard();
}

function placeCard() {
  const saved = selectedPosition === customPosition ? customPoint : undefined;
  const point = previewPoint ?? saved;
  desktop.classList.toggle('custom-position', Boolean(point));
  desktop.classList.toggle('picking-position', Boolean(previewPoint));
  reposition.hidden = !saved;
  card.dataset.position = point ? customPosition : selectedPosition;
  if (point) {
    const x = point.x * workspace.clientWidth - card.offsetWidth / 2;
    const y = point.y * workspace.clientHeight - card.offsetHeight / 2;
    card.style.left = `${Math.max(0, Math.min(x, workspace.clientWidth - card.offsetWidth))}px`;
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

function selectPage(tab) {
  for (const item of tabs) {
    const selected = item === tab;
    item.setAttribute('aria-selected', selected);
    item.tabIndex = selected ? 0 : -1;
    byId(item.getAttribute('aria-controls')).hidden = !selected;
  }
  if (selectedPart?.closest('.settings-page')?.hidden) selectPart(null);
}

tabs.forEach((tab, index) => {
  tab.addEventListener('click', () => selectPage(tab));
  tab.addEventListener('keydown', event => {
    const destination = {
      ArrowLeft: (index + tabs.length - 1) % tabs.length,
      ArrowRight: (index + 1) % tabs.length,
      Home: 0,
      End: tabs.length - 1,
    }[event.key];
    if (destination === undefined) return;
    event.preventDefault();
    selectPage(tabs[destination]);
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

sliders.forEach(([id, , format]) => {
  const input = byId(`${id}-slider`);
  input.addEventListener('input', () => {
    runtimeValues.set(id, input.valueAsNumber);
    renderSlider(id, format);
    renderCard();
  });
});
byId('density').addEventListener('change', renderCard);
languageMenu.addEventListener('change', () => {
  language = languageMenu.value === '1' ? 'en' : 'zh';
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
});
themeMenu.addEventListener('change', renderTheme);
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
  const target = positionTrigger && !positionTrigger.hidden ? positionTrigger : positionMenu;
  target.focus({ preventScroll: true });
  positionTrigger = undefined;
}

function pointOnDesktop(x, y) {
  const bounds = desktop.getBoundingClientRect();
  return { x: (x - bounds.left) / bounds.width, y: (y - bounds.top) / bounds.height };
}

positionMenu.addEventListener('change', () => {
  if (positionMenu.value === customPosition) {
    positionMenu.value = selectedPosition;
    startPositionSelection(positionMenu);
  } else {
    selectedPosition = positionMenu.value;
    renderCard();
  }
});
reposition.addEventListener('click', () => startPositionSelection(reposition));
positionPicker.addEventListener('pointermove', event => {
  previewPoint = pointOnDesktop(event.clientX, event.clientY);
  placeCard();
});
positionPicker.addEventListener('click', event => {
  customPoint = event.detail === 0 ? previewPoint : pointOnDesktop(event.clientX, event.clientY);
  selectedPosition = customPosition;
  positionMenu.value = customPosition;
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
  renderSettings();
  selectPage(tabs[0]);
  if (selectedPart?.hidden) selectPart(byId('native-status'));
});
byId('startup').addEventListener('click', () => {
  if (byId('scenario').value === 'portable') return;
  startupOn = !startupOn;
  renderSettings();
});
byId('demo').addEventListener('click', () => card.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 160 }));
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
  if (['language', 'theme', 'density', 'position'].includes(part)) {
    const selected = byId(part).selectedOptions[0].textContent;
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
      revision = snapshot.revision;
      runtimeValues.clear();
      studio.hidden = false;
      renderSettings();
      byId('density').value = '1';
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
