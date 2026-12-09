'use strict';

const byId = id => document.getElementById(id);
const studio = byId('studio');
const settings = byId('settings');
const card = byId('card');
const desktop = studio.querySelector('.desktop');
const workspace = byId('card-workspace');
const heightSlider = byId('height-slider');
const autoHeight = byId('auto-height');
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
  settings: '设置窗口', heading: '通知设置标题', width: '卡片宽度滑块', height: '卡片高度滑块', duration: '停留时长滑块',
  opacity: '背景不透明度滑块', theme: '主题下拉框', density: '排版下拉框', position: '位置下拉框', status: '通知状态提示',
  demo: '发送样张按钮', access: '通知访问按钮', startup: '开机自启按钮', system: '系统通知设置按钮',
  updates: '检查更新按钮', card: '通知卡片', 'card-title': '通知卡片标题', 'card-body': '通知卡片正文',
};

const formatDip = size => `${size} DIP`;
const sliders = [
  ['width', 'WIDTH', formatDip, 0],
  ['duration', 'DURATION', value => `${(value / 10).toFixed(1)} 秒`],
  ['height', 'HEIGHT', formatDip, 1],
  ['opacity', 'OPACITY', value => `${value}%`, 2],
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

let selectedPart;
let selectedPosition = '0';
let customPoint;
let previewPoint;
let positionTrigger;
const customPosition = '5';
const value = key => model[key];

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

  sliders.forEach(([id, name, format, column]) => {
    const appearance = column !== undefined;
    const bounds = value(appearance ? 'APPEARANCE_TILE_RECT' : 'TILE_RECT');
    const tile = byId(`${id}-tile`);
    const slider = byId(`${id}-slider`);
    const label = byId(`${id}-label`);
    const output = byId(`${id}-value`);
    setBounds(tile, appearance ? offset(bounds, column * value('APPEARANCE_TILE_STEP'), 0) : bounds);
    setBounds(label, value(id === 'height' ? 'HEIGHT_TILE_LABEL_RECT' : 'TILE_LABEL_RECT'));
    setBounds(output, value('TILE_VALUE_RECT'));
    setBounds(slider, value(appearance ? 'APPEARANCE_TILE_TRACK_RECT' : 'TILE_TRACK_RECT'));
    label.textContent = value(`${name}_LABEL`);
    if (id !== 'height') {
      slider.min = value(`MIN_${name}`);
      slider.max = value(`MAX_${name}`);
      slider.value = runtimeValues.get(id) ?? value(`DEFAULT_${name}`);
      renderSlider(id, format);
    }
  });
  setBounds(autoHeight, value('AUTO_HEIGHT_RECT'));
  autoHeight.textContent = value('AUTO_HEIGHT_LABEL');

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
  startupState.textContent = scenario === 'portable' ? '安装后可用' : startupOn ? '开' : '关';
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
  const minHeight = value(`MIN_${variant}_HEIGHT`);
  const height = Math.max(minHeight, runtimeValues.get('height') ?? value(`${variant}_HEIGHT`));
  heightSlider.min = minHeight;
  heightSlider.max = value('MAX_HEIGHT');
  heightSlider.value = height;
  renderSlider('height', formatDip);
  autoHeight.disabled = !runtimeValues.has('height');
  card.style.width = `${byId('width-slider').value}px`;
  card.style.height = `${height}px`;
  card.style.borderRadius = `${single ? height / 2 : value('DOUBLE_RADIUS')}px`;
  card.style.setProperty('--card-opacity', `${opacity}%`);
  studio.style.setProperty('--card-margin', `${value('CARD_MARGIN')}px`);
  desktop.style.setProperty('--workspace-height', `${Math.max(116, height + 2 * value('CARD_MARGIN'))}px`);
  card.classList.toggle('double', !single);
  card.classList.toggle('low-opacity', opacity < 80);
  byId('card-title').style.fontSize = `${value(`${variant}_TITLE_FONT`)}px`;
  byId('card-body').style.fontSize = `${value(`${variant}_BODY_FONT`)}px`;
  byId('card-title').textContent = single ? '示例消息' : '示例应用 · 示例消息';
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
    if (id !== 'height') renderSlider(id, format);
    renderCard();
  });
});
autoHeight.addEventListener('click', () => {
  runtimeValues.delete('height');
  heightSlider.focus({ preventScroll: true });
  renderCard();
});
byId('density').addEventListener('change', renderCard);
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
    const defaultKey = id === 'height'
      ? (byId('density').value === '1' ? 'SINGLE_HEIGHT' : 'DOUBLE_HEIGHT')
      : 'DEFAULT_' + name;
    return '当前预览 ' + format(current) + '，源码默认 ' + format(value(defaultKey)) + '。';
  }
  if (['theme', 'density', 'position'].includes(part)) {
    return '当前选项为「' + byId(part).selectedOptions[0].textContent + '」。';
  }
  return '';
}

send.addEventListener('click', async () => {
  if (!selectedPart) return;
  const part = selectedPart.dataset.part;
  const name = partNames[part];
  const preview = previewValue(part);
  const annotation = document.oai?.annotation;
  if (typeof annotation?.request === 'function') {
    try {
      const result = annotation.request(selectedPart, {
        omitScreenshot: true,
        initialComment: '我想修改 GMsg 的「' + name + '」。',
        metadata: { component: name, source: nativeSource, preview },
      });
      if (result?.accepted) {
        feedback.textContent = '请写下改法，再随聊天发出。';
        return;
      }
    } catch {
      // Browser permissions can prevent an annotation request.
    }
  }
  fallback.value = '我想修改 GMsg 的「' + name + '」。' + preview;
  try {
    await navigator.clipboard.writeText(fallback.value);
    feedback.textContent = '已复制。粘贴到聊天后写下改法。';
  } catch {
    fallback.hidden = false;
    fallback.focus();
    fallback.select();
    feedback.textContent = '按 Ctrl+C 复制部件名。';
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
    byId('build-status').textContent = {
      ready: `已同步到最新编译的 GMsg ${snapshot.values?.version ?? ''}`,
      building: '正在编译 GMsg…',
      error: model ? '编译失败。这里仍显示上一次编译成功的版本。' : 'GMsg 编译失败，请查看预览服务的输出。',
    }[snapshot.status] ?? '正在等候 GMsg 编译结果…';
  } catch {
    byId('build-status').textContent = '连接不到 GMsg 设计预览服务。';
  } finally {
    setTimeout(refreshSource, 1500);
  }
}

refreshSource();
