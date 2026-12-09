'use strict';

const byId = id => document.getElementById(id);
const studio = byId('studio');
const settings = byId('settings');
const card = byId('card');
const partSelect = byId('part');
const fields = byId('fields');
const note = byId('comment');
const feedback = byId('annotation-status');
const fallback = byId('fallback');
const nativeSource = 'src/design.rs';

const rectangleFields = key => ['左边', '上边', '宽度', '高度'].map((label, index) => [`${key}.${index}`, label]);
const parts = {
  settings: ['设置窗口', [['BACKGROUND', '窗口底色'], ['SURFACE', '面板底色'], ['TEXT', '文字颜色'], ['WINDOW_WIDTH', '窗口宽度'], ['WINDOW_HEIGHT', '窗口高度'], ['SETTINGS_FONT', '普通字号']]],
  heading: ['通知设置标题', [['HEADING', '文字'], ['HEADING_FONT', '字号'], ...rectangleFields('HEADING_RECT')]],
  width: ['卡片宽度滑块', [['WIDTH_LABEL', '名称'], ['DEFAULT_WIDTH', '默认宽度'], ['WIDTH_ACCENT', '颜色'], ['VALUE_FONT', '数字字号']]],
  duration: ['停留时长滑块', [['DURATION_LABEL', '名称'], ['DEFAULT_DURATION', '默认时长（0.1 秒）'], ['DURATION_ACCENT', '颜色'], ['VALUE_FONT', '数字字号']]],
  opacity: ['背景不透明度滑块', [['OPACITY_LABEL', '名称'], ['DEFAULT_OPACITY', '默认不透明度（%）'], ['OPACITY_ACCENT', '颜色'], ['VALUE_FONT', '数字字号']]],
  density: ['排版下拉框', [['DENSITY_LABEL', '名称'], ['SINGLE_LABEL', '单行选项'], ['DOUBLE_LABEL', '双行选项'], ['FIELD', '下拉框底色']]],
  position: ['位置下拉框', [['POSITION_LABEL', '名称'], ['FIELD', '下拉框底色']]],
  status: ['通知状态提示', [['PREVIEW_STATUS', '便携预览提示'], ['CONNECTED_STATUS', '已连接提示'], ['CONSENT_STATUS', '未授权提示'], ['WAITING_STATUS', '等待提示'], ['DENIED_STATUS', '权限被拒提示'], ['RETRY_STATUS', '连接失败提示']]],
  demo: ['发送样张按钮', [['DEMO_LABEL', '文字'], ['DEMO_FILL', '底色'], ['DEMO_PRESSED', '按下颜色'], ['DEMO_TEXT', '文字颜色'], ...rectangleFields('DEMO_RECT')]],
  access: ['通知访问按钮', [['CONSENT_BUTTON', '授权按钮'], ['DENIED_BUTTON', '权限设置按钮'], ['RETRY_BUTTON', '重试按钮']]],
  startup: ['开机自启按钮', [['STARTUP_LABEL', '文字'], ...rectangleFields('STARTUP_RECT')]],
  system: ['系统通知设置按钮', [['SYSTEM_NOTIFICATIONS_LABEL', '文字'], ...rectangleFields('SYSTEM_NOTIFICATIONS_RECT')]],
  updates: ['检查更新按钮', [['UPDATES_LABEL', '文字'], ...rectangleFields('UPDATES_RECT')]],
  card: ['通知卡片', [['DEFAULT_WIDTH', '默认宽度'], ['DEFAULT_OPACITY', '默认不透明度（%）'], ['CARD_FILL', '底色'], ['CARD_BORDER', '边框颜色'], ['SINGLE_HEIGHT', '单行高度'], ['DOUBLE_HEIGHT', '双行高度'], ['DOUBLE_RADIUS', '双行圆角']]],
  'card-title': ['通知卡片标题', [['CARD_TITLE', '文字颜色'], ['SINGLE_TITLE_FONT', '单行字号'], ['DOUBLE_TITLE_FONT', '双行字号']]],
  'card-body': ['通知卡片正文', [['CARD_BODY', '文字颜色'], ['SINGLE_BODY_FONT', '单行字号'], ['DOUBLE_BODY_FONT', '双行字号']]],
};

const sliders = [
  ['width', 'WIDTH', value => `${value} DIP`],
  ['duration', 'DURATION', value => `${(value / 10).toFixed(1)} 秒`],
  ['opacity', 'OPACITY', value => `${value}%`],
];
const scenarios = {
  portable: ['PREVIEW_STATUS'], connected: ['CONNECTED_STATUS'],
  consent: ['CONSENT_STATUS', 'CONSENT_BUTTON'], waiting: ['WAITING_STATUS'],
  denied: ['DENIED_STATUS', 'DENIED_BUTTON'], retry: ['RETRY_STATUS', 'RETRY_BUTTON'],
};
const overrides = new Map();
const runtimeValues = new Map();
const editableNumberRanges = { DEFAULT_WIDTH: 'WIDTH', DEFAULT_DURATION: 'DURATION', DEFAULT_OPACITY: 'OPACITY' };
const colorKeys = new Set([
  'BACKGROUND', 'SURFACE', 'EDGE', 'FIELD', 'TEXT', 'MUTED', 'WIDTH_ACCENT', 'DURATION_ACCENT', 'OPACITY_ACCENT',
  'DEMO_FILL', 'DEMO_PRESSED', 'DEMO_TEXT', 'CARD_FILL', 'CARD_BORDER', 'CARD_TITLE', 'CARD_BODY',
]);
let model;
let revision;
let startupOn = false;

function original(key) {
  const [name, index] = key.split('.');
  return index === undefined ? model[name] : model[name][Number(index)];
}

function value(key) {
  return overrides.get(key) ?? original(key);
}

function rectangle(key) {
  return [0, 1, 2, 3].map(index => value(`${key}.${index}`));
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

function renderSettings() {
  for (const key of colorKeys) {
    studio.style.setProperty(`--${key.toLowerCase().replaceAll('_', '-')}`, value(key));
  }
  const width = value('WINDOW_WIDTH');
  studio.style.setProperty('--window-width', `${width}px`);
  for (const key of ['WINDOW_HEIGHT', 'SETTINGS_FONT', 'VALUE_FONT', 'HEADING_FONT']) {
    studio.style.setProperty(`--${key.toLowerCase().replaceAll('_', '-')}`, `${value(key) * 100 / width}cqw`);
  }
  setBounds(settings.querySelector('.heading-icon'), [24, 23, 42, 42]);
  setBounds(byId('heading'), rectangle('HEADING_RECT'));
  byId('heading').textContent = value('HEADING');

  sliders.forEach(([id, name, format], index) => {
    const [x, y, w, h] = rectangle('TILE_RECT');
    const tile = byId(`${id}-tile`);
    const slider = byId(`${id}-slider`);
    const label = byId(`${id}-label`);
    const output = byId(`${id}-value`);
    tile.style.setProperty('--slider-color', value(`${name}_ACCENT`));
    setBounds(tile, [x + index * value('TILE_STEP'), y, w, h]);
    setBounds(label, rectangle('TILE_LABEL_RECT'));
    setBounds(output, rectangle('TILE_VALUE_RECT'));
    setBounds(slider, rectangle('TILE_TRACK_RECT'));
    slider.min = value(`MIN_${name}`);
    slider.max = value(`MAX_${name}`);
    slider.value = runtimeValues.get(id) ?? value(`DEFAULT_${name}`);
    label.textContent = value(`${name}_LABEL`);
    output.textContent = format(Number(slider.value));
  });

  setBounds(settings.querySelector('.choice-surface'), rectangle('CHOICE_GROUP_RECT'));
  setBounds(settings.querySelector('.divider'), rectangle('DIVIDER_RECT'));
  setBounds(settings.querySelector('.status-dot'), rectangle('STATUS_DOT_RECT'));
  for (const [index, id] of ['density', 'position'].entries()) {
    const left = index * value('CHOICE_STEP');
    const selection = offset(rectangle('SELECT_RECT'), left, 0);
    selection[3] = value('SELECT_ROW_HEIGHT') + 5;
    setBounds(byId(id), selection);
    setBounds(byId(`${id}-label`), offset(rectangle('CHOICE_LABEL_RECT'), left, 0));
    byId(`${id}-label`).textContent = value(`${id.toUpperCase()}_LABEL`);
  }
  setOptions(byId('density'), [value('DOUBLE_LABEL'), value('SINGLE_LABEL')]);
  setOptions(byId('position'), ['BOTTOM_RIGHT', 'BOTTOM_LEFT', 'TOP_RIGHT', 'TOP_LEFT', 'TOP_CENTER'].map(value));

  const scenario = byId('scenario').value;
  const [status, access] = scenarios[scenario];
  settings.classList.toggle('connected', scenario === 'connected');
  setBounds(byId('native-status'), rectangle('STATUS_RECT'));
  byId('native-status').textContent = value(status);
  setBounds(byId('access'), rectangle('ACCESS_RECT'));
  byId('access').hidden = !access;
  byId('access').textContent = access ? value(access) : '';
  for (const [id, name] of [['demo', 'DEMO'], ['system', 'SYSTEM_NOTIFICATIONS'], ['updates', 'UPDATES']]) {
    setBounds(byId(id), rectangle(`${name}_RECT`));
    byId(id).textContent = value(`${name}_LABEL`);
  }
  const startup = byId('startup');
  setBounds(startup, rectangle('STARTUP_RECT'));
  const startupState = document.createElement('small');
  startupState.textContent = scenario === 'portable' ? '安装后可用' : startupOn ? '开' : '关';
  startup.classList.toggle('on', scenario !== 'portable' && startupOn);
  startup.replaceChildren(value('STARTUP_LABEL'), startupState);
  const version = settings.querySelector('.version');
  setBounds(version, rectangle('VERSION_RECT'));
  version.textContent = `v${model.version}`;
}

function renderCard() {
  const single = byId('density').value === '1';
  const opacity = Number(byId('opacity-slider').value);
  const variant = single ? 'SINGLE' : 'DOUBLE';
  const height = value(`${variant}_HEIGHT`);
  card.dataset.position = byId('position').value;
  card.style.width = `${byId('width-slider').value}px`;
  card.style.height = `${height}px`;
  card.style.borderRadius = `${single ? height / 2 : value('DOUBLE_RADIUS')}px`;
  card.style.setProperty('--card-opacity', `${opacity}%`);
  studio.style.setProperty('--card-margin', `${value('CARD_MARGIN')}px`);
  card.classList.toggle('double', !single);
  card.classList.toggle('low-opacity', opacity < 80);
  byId('card-title').style.fontSize = `${value(`${variant}_TITLE_FONT`)}px`;
  byId('card-body').style.fontSize = `${value(`${variant}_BODY_FONT`)}px`;
  byId('card-title').textContent = single ? '示例消息' : '示例应用 · 示例消息';
}

function changedFields() {
  return parts[partSelect.value][1].filter(([key]) => overrides.has(key));
}

function clearFeedback() {
  feedback.textContent = '';
  byId('fallback-label').hidden = true;
}

function renderInspector() {
  const [, properties] = parts[partSelect.value];
  fields.replaceChildren(...properties.map(([key, labelText]) => {
    const label = document.createElement('label');
    label.className = 'field-row';
    const input = document.createElement('input');
    input.value = value(key);
    if (colorKeys.has(key)) {
      input.type = 'color';
    } else if (typeof original(key) === 'number') {
      input.type = 'number';
      const range = editableNumberRanges[key];
      input.min = range ? value(`MIN_${range}`) : key.endsWith('.0') || key.endsWith('.1') ? 0 : 1;
      input.max = range ? value(`MAX_${range}`) : 2048;
      input.step = key.endsWith('_FONT') && key.startsWith('DOUBLE_') ? 0.5 : 1;
    } else {
      input.type = 'text';
      input.maxLength = 48;
      input.required = true;
    }
    input.addEventListener('input', () => {
      if (!input.validity.valid || input.value === '') return;
      const edited = input.type === 'number' ? input.valueAsNumber : input.value;
      if (edited === original(key)) overrides.delete(key);
      else overrides.set(key, edited);
      if (key.startsWith('DEFAULT_')) runtimeValues.delete(key.slice('DEFAULT_'.length).toLowerCase());
      renderSettings();
      renderCard();
      byId('reset').disabled = changedFields().length === 0;
      clearFeedback();
    });
    label.append(labelText, input);
    return label;
  }));
  byId('reset').disabled = changedFields().length === 0;
}

function selectedTarget() {
  const target = studio.querySelector(`[data-part="${partSelect.value}"]`);
  return target && !target.hidden ? target : settings;
}

function selectPart(part) {
  studio.querySelector('.selected')?.classList.remove('selected');
  partSelect.value = part;
  selectedTarget().classList.add('selected');
  renderInspector();
  clearFeedback();
}

function annotationText(name, changes, comment) {
  return [`GMsg · ${name}`, `设计参数在 ${nativeSource}。请修改 GMsg 源码并用原生样张验证。`, ...changes, comment].filter(Boolean).join('\n');
}

partSelect.replaceChildren(...Object.entries(parts).map(([id, [label]]) => new Option(label, id)));
partSelect.addEventListener('change', () => {
  if (partSelect.value === 'access' && byId('access').hidden) {
    byId('scenario').value = 'consent';
    renderSettings();
  }
  selectPart(partSelect.value);
});
studio.querySelector('.desktop').addEventListener('click', event => {
  const part = event.target.closest('[data-part]')?.dataset.part;
  if (part && part !== partSelect.value) selectPart(part);
});
sliders.forEach(([id, , format]) => {
  const input = byId(`${id}-slider`);
  input.addEventListener('input', () => {
    runtimeValues.set(id, input.valueAsNumber);
    byId(`${id}-value`).textContent = format(input.valueAsNumber);
    renderCard();
  });
});
for (const id of ['density', 'position']) {
  byId(id).addEventListener('change', () => {
    renderCard();
    if (partSelect.value !== id) selectPart(id);
  });
}
byId('scenario').addEventListener('change', () => {
  renderSettings();
  selectPart(partSelect.value === 'access' && byId('access').hidden ? 'status' : partSelect.value);
});
byId('startup').addEventListener('click', () => {
  if (byId('scenario').value === 'portable') return;
  startupOn = !startupOn;
  renderSettings();
});
byId('demo').addEventListener('click', () => card.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 160 }));
byId('reset').addEventListener('click', () => {
  for (const [key] of changedFields()) overrides.delete(key);
  renderSettings();
  renderCard();
  renderInspector();
  clearFeedback();
});
note.addEventListener('input', clearFeedback);

byId('send').addEventListener('click', async () => {
  const [name] = parts[partSelect.value];
  const comment = note.value.trim();
  const changes = changedFields().map(([key, label]) =>
    `${label}（${key}） ${JSON.stringify(original(key))} → ${JSON.stringify(value(key))}`);
  if (!comment && changes.length === 0) {
    feedback.textContent = '先写一句改法，或者调整上面的参数。';
    note.focus();
    return;
  }
  const detail = changes.join('\n');
  const annotations = document.oai?.annotation;
  if (typeof annotations?.request === 'function' && detail.length <= 256) {
    try {
      const result = annotations.request(selectedTarget(), {
        omitScreenshot: true,
        initialComment: comment || `请把「${name}」的改动写进 GMsg 源码。`,
        metadata: { component: name, source: nativeSource, changes: detail },
      });
      if (result?.accepted) {
        feedback.textContent = '已请求打开纯文字批注。确认文字后保存，再随聊天发出。';
        return;
      }
    } catch {
      // The local browser may have disabled website annotation requests.
    }
  }
  fallback.value = annotationText(name, changes, comment);
  byId('fallback-label').hidden = false;
  try {
    await navigator.clipboard.writeText(fallback.value);
    feedback.textContent = '已复制纯文字。粘贴到 Codex 聊天里即可。';
  } catch {
    fallback.focus();
    fallback.select();
    feedback.textContent = '纯文字已选中。按 Ctrl+C 复制，粘贴到 Codex 聊天里。';
  }
});

async function refreshSource() {
  try {
    const response = await fetch('/design-model.json', { cache: 'no-store' });
    if (!response.ok) throw new Error('Design server unavailable');
    const snapshot = await response.json();
    if (snapshot.values && snapshot.revision !== revision) {
      const selected = model ? partSelect.value : 'demo';
      model = snapshot.values;
      revision = snapshot.revision;
      overrides.clear();
      runtimeValues.clear();
      studio.hidden = false;
      renderSettings();
      byId('density').value = '1';
      renderCard();
      selectPart(selected);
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
