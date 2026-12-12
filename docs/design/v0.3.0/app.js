// GMsg v0.3.0 Interactive UI Prototype — Application Logic

const DEFAULTS = {
  themeMode: 'system',
  singleLine: false,
  maxStack: 1,
  width: 276,
  opacity: 100,
  duration: 5 // UX research optimal default: 5s (peripheral detect + saccade + glance reading)
};

const I18N = {
  zh: {
    title: '通知设置',
    normal: '通知正常',
    displayGroup: '通知显示',
    systemGroup: '系统设置',
    preview: '实时预览',
    sources: '通知来源',
    rules: '默认显示所有通知。关闭开关仅影响该应用的 GMsg 弹窗。',
    autoSave: '更改自动保存到此浏览器',
    saved: '已保存',
    unsaved: '保存失败，仅本次有效',
    permissionHint: '未获授权，暂时无法显示通知。',
    permissionToggle: '模拟关闭',
    pauseMenu: '暂停或恢复通知',
    pauseUntil: '暂停至 ',
    undone: '已撤销',
    mutedUntil: '已暂停',
    muteOpt1h: '暂停 1 小时',
    muteOptToday: '暂停至今天结束',
    muteOptUntil: '暂停至手动恢复',
    muteOptResume: '恢复通知',
    tab0: '通用',
    tab1: '外观',
    tab2: '应用',
    startup: '开机自启',
    sysNotif: 'Windows 通知权限',
    permOn: '已开启',
    permOff: '未授权',
    settings: '设置',
    permEnableBtn: '模拟授权',
    position: '显示位置',
    optBr: '右下角',
    optTr: '右上角',
    optBl: '左下角',
    optTl: '左上角',
    optCustom: '自定义…',
    display: '显示屏幕',
    dispPrimary: '主屏幕',
    dispCursor: '跟随鼠标',
    hideBody: '隐藏正文',
    hiddenPreview: '收到一条新消息',
    sound: '提示音',
    soundSys: '跟随系统',
    soundOff: '关闭',
    language: '语言',
    themeMode: '主题模式',
    themeSys: '跟随系统',
    themeLight: '浅色',
    themeDark: '深色',
    cardStyle: '卡片样式',
    single: '单行',
    double: '双行',
    maxStack: '同时显示通知',
    width: '卡片宽度',
    opacity: '背景不透明度',
    duration: '停留时长',
    addApp: '添加应用',
    addBtn: '添加',
    addPlaceholder: '应用名或进程，如 QQ.exe',
    appAdded: '已接入提醒',
    emptyTitle: '尚未添加自定义应用',
    emptySub: '系统已接入的应用会自动提醒，可在此补充未接入的软件',
    errEmpty: '请输入应用名或进程名',
    errInvalid: '名称不能包含 / \\ : * ? " < > |',
    errDuplicate: '该应用已在列表中',
    subHideBody: '隐藏该应用正文',
    subMute1h: '临时暂停 1 小时',
    subMutedTag: '已暂停 1 小时',
    removeAria: '移除',
    dismissAria: '关闭通知',
    removedPrefix: '已移除',
    removedResult: '，已恢复默认提醒规则',
    undo: '撤销',
    reset: '恢复默认外观',
    whisperMuted: '通知已暂停',
    whisperNoPerm: '请先开启通知权限',
    sample: '测试通知',
    recentTitle: '最近通知',
    recentEmpty: '暂无未读通知',
    markAllRead: '全部已读',
    trayHint: '单击查看最近通知，双击打开设置',
    trayOpen: '打开设置',
    trayMuteOn: '暂停通知',
    trayMuteOff: '恢复通知',
    trayUpdate: '检查更新',
    trayHide: '隐藏窗口',
    trayQuit: '退出 GMsg',
    quitState: 'GMsg 已退出',
    relaunch: '重新启动',
    ctxMute1h: '此应用暂停 1 小时',
    ctxBlockApp: '不再提醒此应用',
    jumpedTo: '已跳转至',
    mutedAppMsg: '已暂停 1 小时',
    blockedAppMsg: '已关闭提醒',
    mergedSuffix: '条新消息',
    checkingUpdate: '检查中…',
    updateAvailable: '↑ 更新 v0.4.0',
    downloading: '下载中',
    verifying: '校验中…',
    upToDate: '已是最新',
    updatedToast: '已更新至 v0.4.0',
    pickerApp: '微信',
    pickerHint: '点击确认位置',
    openedSettings: '网页仅模拟权限，不读取系统通知。',
    permRestored: '已模拟恢复通知权限',
    posUpdated: '位置已更新',
    posSet: '已设为此位置',
    resetDone: '已恢复默认外观',
    liveApp: '微信',
    liveSender: '张三',
    liveBody: '下午三点会议室见',
    demos: [
      ['wechat', '微信', '在吗？', 'team', '张三'],
      ['wechat', '微信', '下午三点会议室见', 'team', '张三'],
      ['wechat', '微信', '记得带电脑', 'team', '张三'],
      ['mail', '邮件', '明天下午的项目评审会改到周五上午十点，请提前准备好项目资料和最新的设计稿。'],
      ['calendar', '日历', '15 分钟后开始产品周会'],
      ['messages', '企业协作超长应用名称测试', '验证码 482910（5 分钟有效）']
    ]
  },
  en: {
    title: 'Notifications',
    normal: 'Alerts on',
    displayGroup: 'Notifications',
    systemGroup: 'System',
    preview: 'Live preview',
    sources: 'Notification sources',
    rules: 'All alerts appear by default. Switches affect only GMsg pop-ups.',
    autoSave: 'Changes are saved in this browser',
    saved: 'Saved',
    unsaved: 'Not saved · session only',
    permissionHint: 'Access is off. Alerts are unavailable.',
    permissionToggle: 'Simulate denial',
    pauseMenu: 'Pause or resume alerts',
    pauseUntil: 'Paused until ',
    undone: 'Undone',
    mutedUntil: 'Paused',
    muteOpt1h: 'Pause for 1 hour',
    muteOptToday: 'Pause until midnight',
    muteOptUntil: 'Pause until resumed',
    muteOptResume: 'Resume Alerts',
    tab0: 'General',
    tab1: 'Appearance',
    tab2: 'Apps',
    startup: 'Launch at Login',
    sysNotif: 'Windows Permission',
    permOn: 'Enabled',
    permOff: 'Not Allowed',
    settings: 'Settings',
    permEnableBtn: 'Simulate access',
    position: 'Position',
    optBr: 'Bottom Right',
    optTr: 'Top Right',
    optBl: 'Bottom Left',
    optTl: 'Top Left',
    optCustom: 'Custom…',
    display: 'Display',
    dispPrimary: 'Primary',
    dispCursor: 'Follow Cursor',
    hideBody: 'Hide Preview',
    hiddenPreview: 'New message',
    sound: 'Sound',
    soundSys: 'System',
    soundOff: 'Off',
    language: 'Language',
    themeMode: 'Theme',
    themeSys: 'Auto',
    themeLight: 'Light',
    themeDark: 'Dark',
    cardStyle: 'Layout',
    single: '1-Line',
    double: '2-Line',
    maxStack: 'Visible alerts',
    width: 'Width',
    opacity: 'Bg Opacity',
    duration: 'Duration',
    addApp: 'Add App',
    addBtn: 'Add',
    addPlaceholder: 'App name or .exe (e.g. QQ.exe)',
    appAdded: 'Alert source added',
    emptyTitle: 'No custom apps yet',
    emptySub: 'System alerts work automatically; add unhooked desktop apps here',
    errEmpty: 'Enter an app or process name',
    errInvalid: 'Cannot contain / \\ : * ? " < > |',
    errDuplicate: 'This app is already in the list',
    subHideBody: 'Hide preview for this app',
    subMute1h: 'Mute for 1 hour',
    subMutedTag: 'Muted 1h',
    removeAria: 'Remove',
    dismissAria: 'Dismiss notification',
    removedPrefix: 'Removed',
    removedResult: ' · Default alerts restored',
    undo: 'Undo',
    reset: 'Reset Appearance',
    whisperMuted: 'Alerts Paused',
    whisperNoPerm: 'Enable Windows permission first',
    sample: 'Test Alert',
    recentTitle: 'Recent Alerts',
    recentEmpty: 'No unread alerts',
    markAllRead: 'Clear All',
    trayHint: 'Click for recent notifications, double-click for settings',
    trayOpen: 'Open Settings',
    trayMuteOn: 'Pause alerts',
    trayMuteOff: 'Resume Alerts',
    trayUpdate: 'Check for Updates',
    trayHide: 'Hide Window',
    trayQuit: 'Quit GMsg',
    quitState: 'GMsg is closed',
    relaunch: 'Relaunch',
    ctxMute1h: 'Mute App for 1h',
    ctxBlockApp: 'Stop Alerts from App',
    jumpedTo: 'Switched to',
    mutedAppMsg: 'muted for 1h',
    blockedAppMsg: 'alerts disabled',
    mergedSuffix: 'new messages',
    checkingUpdate: 'Checking…',
    updateAvailable: '↑ Update v0.4.0',
    downloading: 'Downloading',
    verifying: 'Verifying…',
    upToDate: 'Up to date',
    updatedToast: 'Updated to v0.4.0',
    pickerApp: 'WeChat',
    pickerHint: 'Click to place',
    openedSettings: 'This preview cannot read Windows alerts.',
    permRestored: 'Simulated access restored',
    posUpdated: 'Position updated',
    posSet: 'Custom position saved',
    resetDone: 'Appearance defaults restored',
    liveApp: 'WeChat',
    liveSender: 'Sam',
    liveBody: 'Meeting at 3 PM in Room B',
    demos: [
      ['wechat', 'WeChat', 'Are you free?', 'team', 'Sam'],
      ['wechat', 'WeChat', 'Meeting at 3 PM in Room B', 'team', 'Sam'],
      ['wechat', 'WeChat', 'Bring your laptop', 'team', 'Sam'],
      ['mail', 'Mail', 'The project review has moved to Friday at 10 AM. Please bring your notes and the latest designs.'],
      ['calendar', 'Calendar', 'Product sync in 15 minutes'],
      ['messages', 'Very Long Enterprise Workspace App', 'Code 482910 (5 min)']
    ]
  }
};

const state = {
  lang: 'zh',
  themeMode: DEFAULTS.themeMode,
  isDark: false,
  tab: 0,
  minimized: false,
  quit: false,
  muteMode: null, // null | '1h' | 'today' | 'untilOff'
  permGranted: true,
  soundMode: 'system', // 'system' | 'off'
  singleLine: DEFAULTS.singleLine,
  maxStack: DEFAULTS.maxStack,
  displayTarget: 'primary',
  hideBody: false,
  position: 'br',
  customCoords: { x: 24, y: 24 },
  toasts: [],
  recentMessages: [],
  seq: 0,
  nextDemo: 0,
  livePreviewToastId: null,
  expandedAppId: null,
  muteUntil: 0,
  ctxToastItem: null,
  appMutedUntil: {}, // { iconKey: timestamp }
  blockedApps: new Set(),
  customApps: [
    { id: 'wechat', zh: '微信', en: 'WeChat', proc: 'WeChat.exe', enabled: true, hideBody: false }
  ],
  version: 'v0.3.0',
  updateStage: 'idle',
  downloadPct: 0
};

const PRESET_APPS = [
  { id: 'qq', zh: 'QQ', en: 'QQ', proc: 'QQ.exe' },
  { id: 'telegram', zh: 'Telegram', en: 'Telegram', proc: 'Telegram.exe' },
  { id: 'feishu', zh: '飞书', en: 'Lark', proc: 'Feishu.exe' },
  { id: 'dingtalk', zh: '钉钉', en: 'DingTalk', proc: 'DingTalk.exe' },
  { id: 'discord', zh: 'Discord', en: 'Discord', proc: 'Discord.exe' }
];

function t(key) {
  return I18N[state.lang][key];
}

function setLanguage(lang, idx) {
  state.lang = lang;
  document.documentElement.lang = lang === 'zh' ? 'zh-CN' : 'en';
  document.getElementById('langThumb').style.transform = `translateX(${idx * 68}px)`;
  document.querySelectorAll('[data-lang-idx]').forEach(b => {
    const active = Number(b.dataset.langIdx) === idx;
    b.classList.toggle('active', active);
    b.setAttribute('aria-checked', String(active));
  });
  applyLanguage();
  savePreferences();
}

/* Arrow-key accessibility for all role="radiogroup" segmented controls (#21) */
function onSegKeydown(e) {
  if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return;
  const group = e.currentTarget;
  const btns = Array.from(group.querySelectorAll('[role="radio"]'));
  const cur = btns.indexOf(document.activeElement);
  if (cur === -1) return;
  e.preventDefault();
  const next = (cur + (e.key === 'ArrowRight' ? 1 : -1) + btns.length) % btns.length;
  btns[next].focus();
  btns[next].click();
}

function applyLanguage() {
  const map = {
    txtDisplayGroup: 'displayGroup',
    txtSystemGroup: 'systemGroup',
    previewTitle: 'preview',
    sourcesTitle: 'sources',
    sourcesHint: 'rules',
    txtTitle: 'title',
    txtTab0: 'tab0',
    txtTab1: 'tab1',
    txtTab2: 'tab2',
    txtStartup: 'startup',
    txtSysNotif: 'sysNotif',
    txtPosition: 'position',
    optBr: 'optBr',
    optTr: 'optTr',
    optBl: 'optBl',
    optTl: 'optTl',
    optCustom: 'optCustom',
    txtDisplay: 'display',
    txtDispPrimary: 'dispPrimary',
    txtDispCursor: 'dispCursor',
    txtHideBody: 'hideBody',
    txtSound: 'sound',
    txtSoundSys: 'soundSys',
    txtSoundOff: 'soundOff',
    txtLanguage: 'language',
    txtThemeMode: 'themeMode',
    txtThemeSys: 'themeSys',
    txtThemeLight: 'themeLight',
    txtThemeDark: 'themeDark',
    txtCardStyle: 'cardStyle',
    txtSingle: 'single',
    txtDouble: 'double',
    txtMaxStack: 'maxStack',
    txtWidth: 'width',
    txtOpacity: 'opacity',
    txtDuration: 'duration',
    txtAddApp: 'addApp',
    btnConfirmAdd: 'addBtn',
    txtEmptyTitle: 'emptyTitle',
    txtEmptySub: 'emptySub',
    btnReset: 'reset',
    btnSample: 'sample',
    txtRecentTitle: 'recentTitle',
    btnMarkAllRead: 'markAllRead',
    btnRecentOpen: 'settings',
    trayOpenItem: 'trayOpen',
    traySampleItem: 'sample',
    trayUpdateItem: 'trayUpdate',
    trayHideItem: 'trayHide',
    trayQuitItem: 'trayQuit',
    txtQuitState: 'quitState',
    btnRelaunch: 'relaunch',
    muteOpt1h: 'muteOpt1h',
    muteOptToday: 'muteOptToday',
    muteOptUntil: 'muteOptUntil',
    muteOptResume: 'muteOptResume',
    ctxMute1h: 'ctxMute1h',
    ctxBlockApp: 'ctxBlockApp',
    undoActionBtn: 'undo',
    txtPickerApp: 'pickerApp',
    txtPickerHint: 'pickerHint'
  };
  Object.entries(map).forEach(([id, key]) => {
    const el = document.getElementById(id);
    if (el) el.textContent = t(key);
  });
  const input = document.getElementById('inputAppName');
  if (input) input.placeholder = t('addPlaceholder');
  document.getElementById('mutePill').title = t('pauseMenu');
  const tray = document.getElementById('trayBtn');
  tray.title = t('trayHint');
  tray.setAttribute('aria-label', 'GMsg · ' + tray.title);
  document.getElementById('btnMinimize').setAttribute('aria-label', t('trayHide'));
  document.getElementById('btnUpdate').title = t('trayUpdate');
  document.querySelectorAll('[role="radiogroup"]').forEach(group => {
    group.setAttribute('aria-labelledby', group.previousElementSibling.id);
  });
  document.querySelectorAll('[data-stack-idx]').forEach((button, i) => {
    button.textContent = (i + 1) + (state.lang === 'zh' ? ' 条' : '');
  });
  syncSectionTitle();
  syncPermUI();
  renderUpdateBtn();
  syncMuteUI();
}

function syncSectionTitle() {
  const el = document.getElementById('txtSectionTitle');
  if (el) el.textContent = t('tab' + state.tab);
}

// ---------- Lightweight Self-Update (GitHub Releases latest.json + SHA-256) ----------
let updateTimer = null;

function renderUpdateBtn() {
  const btn = document.getElementById('btnUpdate');
  if (!btn) return;
  const s = state.updateStage;
  btn.classList.toggle('has-update', s === 'available' || s === 'downloading' || s === 'verifying');
  if (s === 'idle') btn.textContent = state.version;
  else if (s === 'checking') btn.textContent = t('checkingUpdate');
  else if (s === 'available') btn.textContent = t('updateAvailable');
  else if (s === 'downloading') btn.textContent = `${t('downloading')} ${state.downloadPct}%`;
  else if (s === 'verifying') btn.textContent = t('verifying');
  else if (s === 'latest') btn.textContent = t('upToDate');
}

function onUpdateBtnClick() {
  if (state.updateStage === 'idle') {
    checkForUpdates();
  } else if (state.updateStage === 'available') {
    startSelfUpdate();
  }
}

function checkForUpdates() {
  if (state.updateStage === 'checking' || state.updateStage === 'downloading' || state.updateStage === 'verifying') return;
  clearTimeout(updateTimer);
  state.updateStage = 'checking';
  renderUpdateBtn();
  updateTimer = setTimeout(() => {
    if (state.version === 'v0.3.0') {
      state.updateStage = 'available';
      renderUpdateBtn();
    } else {
      state.updateStage = 'latest';
      renderUpdateBtn();
      updateTimer = setTimeout(() => {
        state.updateStage = 'idle';
        renderUpdateBtn();
      }, 1500);
    }
  }, 650);
}

function startSelfUpdate() {
  state.updateStage = 'downloading';
  state.downloadPct = 0;
  renderUpdateBtn();
  const iv = setInterval(() => {
    state.downloadPct = Math.min(100, state.downloadPct + 20);
    renderUpdateBtn();
    if (state.downloadPct >= 100) {
      clearInterval(iv);
      state.updateStage = 'verifying';
      renderUpdateBtn();
      setTimeout(() => {
        const win = document.getElementById('gmsgWindow');
        win.classList.remove('win-restarting');
        void win.offsetWidth;
        win.classList.add('win-restarting');
        state.version = 'v0.4.0';
        state.updateStage = 'idle';
        renderUpdateBtn();
        if (!isSuppressed()) spawnToast(t('updatedToast'), 'GMsg');
      }, 480);
    }
  }, 150);
}

function resetDemoVersion(e) {
  e.preventDefault();
  state.version = 'v0.3.0';
  state.updateStage = 'idle';
  renderUpdateBtn();
}

// ---------- Authentic Per-App Vector Icons ----------
const KNOWN_APP_ICONS = new Set(['wechat', 'mail', 'calendar', 'messages', 'qq', 'telegram', 'feishu', 'dingtalk', 'discord']);
const FALLBACK_COLORS = ['#007AFF', '#34C759', '#FF9500', '#AF52DE', '#FF2D55', '#5856D6', '#00C7BE'];

function resolveIconKey(nameOrKey) {
  const s = String(nameOrKey || '').toLowerCase();
  if (s === 'gmsg') return 'gmsg';
  if (KNOWN_APP_ICONS.has(s)) return s;
  if (s.includes('微信') || s.includes('wechat')) return 'wechat';
  if (s.includes('邮件') || s.includes('mail')) return 'mail';
  if (s.includes('日历') || s.includes('calendar')) return 'calendar';
  if (s.includes('信息') || s.includes('message')) return 'messages';
  if (s.includes('qq')) return 'qq';
  if (s.includes('telegram')) return 'telegram';
  if (s.includes('飞书') || s.includes('lark') || s.includes('feishu')) return 'feishu';
  if (s.includes('钉钉') || s.includes('dingtalk')) return 'dingtalk';
  if (s.includes('discord')) return 'discord';
  return 'custom';
}

function renderAppIconMarkup(iconKey, displayName, sizeClass = 'w-6 h-6') {
  const key = resolveIconKey(iconKey || displayName);
  if (key === 'gmsg') {
    return `<svg class="${sizeClass} flex-shrink-0" aria-label="GMsg"><use href="#gmsg-owl-logo"/></svg>`;
  }
  if (KNOWN_APP_ICONS.has(key)) {
    return `<svg class="${sizeClass} flex-shrink-0" aria-label="${displayName}"><use href="#app-icon-${key}"/></svg>`;
  }
  const ch = (displayName || 'A').trim().charAt(0).toUpperCase();
  let hash = 0;
  for (let i = 0; i < ch.length; i++) hash = (hash * 31 + ch.charCodeAt(i)) % FALLBACK_COLORS.length;
  const bg = FALLBACK_COLORS[Math.abs(hash) % FALLBACK_COLORS.length];
  return `<span class="${sizeClass} rounded-[6px] flex items-center justify-center text-white text-xs font-semibold flex-shrink-0" style="background:${bg};">${ch}</span>`;
}

// ---------- Custom Apps (Secondary Settings #7, Empty State #9, Validation #11, Undo #4, i18n ARIA #24) ----------
function getAppDisplayName(app) {
  return state.lang === 'zh' ? (app.zh || app.name) : (app.en || app.name);
}

function isAppMutedNow(iconKey) {
  return (state.appMutedUntil[iconKey] || 0) > Date.now();
}

function updateSourceCount() {
  document.getElementById('appEmptyState').classList.toggle('hidden', state.customApps.length > 0);
  const count = state.customApps.filter(app => app.enabled && !isAppMutedNow(app.id)).length;
  document.getElementById('sourcesCount').textContent = state.lang === 'zh'
    ? '已启用 ' + count + ' / ' + state.customApps.length
    : count + ' of ' + state.customApps.length + ' enabled';
}

function createSourceRow(app) {
  const label = getAppDisplayName(app);
  const wrap = document.createElement('div');
  wrap.id = 'source-' + app.id;
  wrap.className = 'rounded-[9px] overflow-hidden';

  const row = document.createElement('div');
  row.className = 'row';
  row.innerHTML = `
    <button class="app-details flex items-center gap-2.5 min-w-0" aria-expanded="false">
      ${renderAppIconMarkup(app.id, label, 'w-5 h-5')}
      <span class="row-label truncate">${label}</span>
      ${app.proc ? `<span class="text-xs truncate" style="color: var(--ink-tertiary);">${app.proc}</span>` : ''}
      <span class="chevron" aria-hidden="true"></span>
    </button>
    <div class="flex items-center gap-3">
      <button class="row-remove" aria-label="${t('removeAria')} ${label}" onclick="removeCustomApp('${app.id}')">×</button>
      <button class="toggle" role="switch" aria-label="${label}" aria-checked="${app.enabled}" onclick="toggleCustomApp('${app.id}', this)">
        <span class="toggle-knob"></span>
      </button>
    </div>
  `;
  wrap.appendChild(row);

  row.querySelector('.app-details').onclick = () => {
    state.expandedAppId = state.expandedAppId === app.id ? null : app.id;
    syncAppOptions();
  };
  return wrap;
}

// One shared disclosure, created only when a row is first expanded.
function syncAppOptions() {
  const list = document.getElementById('appSourceList');
  const previous = list.querySelector('[aria-expanded="true"]');
  const panel = list.querySelector('.app-sub');
  const app = state.customApps.find(a => a.id === state.expandedAppId);
  if (previous) previous.setAttribute('aria-expanded', 'false');
  if (!app) {
    panel?.remove();
    return;
  }
  const row = document.getElementById('source-' + app.id);
  row.querySelector('.app-details').setAttribute('aria-expanded', 'true');
  const options = panel || document.getElementById('appOptions').content.firstElementChild.cloneNode(true);
  if (options.parentElement !== row) row.appendChild(options);
  const buttons = options.querySelectorAll('button');
  for (const [i, key] of ['subHideBody', 'subMute1h'].entries()) {
    const button = buttons[i];
    button.previousElementSibling.textContent = t(key);
    button.setAttribute('aria-label', getAppDisplayName(app) + ' · ' + t(key));
    button.setAttribute('aria-checked', String(i ? isAppMutedNow(app.id) : app.hideBody));
  }
}

function syncSourceRow(app, index) {
  const list = document.getElementById('appSourceList');
  let row = document.getElementById('source-' + app.id);
  if (!row) {
    row = createSourceRow(app);
    list.insertBefore(row, list.children[index] || null);
  }
  const tag = row.querySelector('.app-muted');
  if (isAppMutedNow(app.id)) {
    if (!tag) {
      const badge = document.createElement('span');
      badge.className = 'app-muted';
      badge.textContent = t('subMutedTag');
      row.querySelector('.chevron').before(badge);
    }
  } else tag?.remove();
  row.querySelector('.row .toggle').setAttribute('aria-checked', String(app.enabled));
}

function updateSource(id) {
  if (!settingsVisible(2)) return;
  const index = state.customApps.findIndex(a => a.id === id);
  const row = document.getElementById('source-' + id);
  if (index < 0) row?.remove();
  else syncSourceRow(state.customApps[index], index);
  if (state.expandedAppId === id) syncAppOptions();
  updateSourceCount();
  if ((index < 0 || !row) && !document.getElementById('addAppComposer').classList.contains('hidden')) renderQuickApps();
}

function mountAppSources() {
  state.customApps.forEach(syncSourceRow);
  if (state.expandedAppId) syncAppOptions();
  updateSourceCount();
  if (!document.getElementById('addAppComposer').classList.contains('hidden')) renderQuickApps();
}

function renderQuickApps() {
  const chips = document.getElementById('quickAppChips');
  chips.innerHTML = '';
  const existingIds = new Set(state.customApps.map(a => a.id));
  PRESET_APPS.filter(p => !existingIds.has(p.id)).forEach(p => {
    const btn = document.createElement('button');
    btn.className = 'quick-chip';
    btn.textContent = '+ ' + getAppDisplayName(p);
    btn.onclick = () => addPresetApp(p);
    chips.appendChild(btn);
  });
}

function toggleAppHideBody(id, btn) {
  const target = state.customApps.find(a => a.id === id);
  if (!target) return;
  target.hideBody = !target.hideBody;
  btn.setAttribute('aria-checked', String(target.hideBody));
  refreshToasts();
  savePreferences();
}

function toggleAppMute1h(iconKey) {
  if (isAppMutedNow(iconKey)) {
    delete state.appMutedUntil[iconKey];
  } else {
    state.appMutedUntil[iconKey] = Date.now() + 3600 * 1000;
  }
  updateSource(iconKey);
  schedulePauseExpiry();
  savePreferences();
}

function clearAppError() {
  const err = document.getElementById('appInputError');
  if (err) { err.textContent = ''; err.classList.add('hidden'); }
}

function showAppError(msg) {
  const err = document.getElementById('appInputError');
  if (err) { err.textContent = msg; err.classList.remove('hidden'); }
}

function toggleAddComposer(show) {
  document.getElementById('btnShowAddApp').classList.toggle('hidden', show);
  document.getElementById('addAppComposer').classList.toggle('hidden', !show);
  clearAppError();
  if (show) {
    renderQuickApps();
    const input = document.getElementById('inputAppName');
    input.value = '';
    input.focus();
  } else {
    document.getElementById('quickAppChips').replaceChildren();
    document.getElementById('btnShowAddApp').focus();
  }
}

function addPresetApp(preset) {
  if (state.customApps.some(a => a.id === preset.id)) return;
  state.blockedApps.delete(preset.id);
  state.customApps.push({ ...preset, enabled: true, hideBody: false });
  toggleAddComposer(false);
  updateSource(preset.id);
  savePreferences();
  if (!isSuppressed()) spawnToast(t('appAdded'), getAppDisplayName(preset), preset.id);
}

function addCustomAppFromInput() {
  const input = document.getElementById('inputAppName');
  const raw = input.value.trim();
  if (!raw) {
    showAppError(t('errEmpty'));
    input.focus();
    return;
  }
  if (/[\\/:*?"<>|]/.test(raw) || raw === '.exe') {
    showAppError(t('errInvalid'));
    input.focus();
    return;
  }
  const isExe = /\.exe$/i.test(raw);
  const displayName = isExe ? raw.replace(/\.exe$/i, '').trim() : raw;
  if (!displayName) {
    showAppError(t('errEmpty'));
    return;
  }
  const proc = isExe ? raw : `${displayName}.exe`;
  const dup = state.customApps.some(a =>
    a.proc.toLowerCase() === proc.toLowerCase() ||
    (a.zh && a.zh.toLowerCase() === displayName.toLowerCase()) ||
    (a.en && a.en.toLowerCase() === displayName.toLowerCase())
  );
  if (dup) {
    showAppError(t('errDuplicate'));
    input.focus();
    return;
  }
  clearAppError();
  const knownKey = resolveIconKey(displayName);
  const id = KNOWN_APP_ICONS.has(knownKey) ? knownKey : 'app-' + Date.now();
  if (state.customApps.some(a => a.id === id)) {
    showAppError(t('errDuplicate'));
    return;
  }
  state.blockedApps.delete(id);
  state.customApps.push({ id, zh: displayName, en: displayName, proc, enabled: true, hideBody: false });
  toggleAddComposer(false);
  updateSource(id);
  savePreferences();
  if (!isSuppressed()) spawnToast(t('appAdded'), displayName, id);
}

function toggleCustomApp(id, btn) {
  const target = state.customApps.find(a => a.id === id);
  if (!target) return;
  target.enabled = !target.enabled;
  btn.setAttribute('aria-checked', String(target.enabled));
  const key = target.id;
  if (target.enabled) state.blockedApps.delete(key);
  updateSourceCount();
  savePreferences();
}

let snackbarTimer = null;
function showSnackbar(text, undo = null) {
  const bar = document.getElementById('undoBar');
  document.getElementById('undoText').textContent = text;
  const btn = document.getElementById('undoActionBtn');
  btn.classList.toggle('hidden', !undo);
  btn.onclick = undo ? () => {
    if (undo() === false) {
      showSnackbar(t('errDuplicate'));
      return;
    }
    savePreferences();
    showSnackbar(t('undone'));
  } : null;
  bar.classList.remove('hidden');
  clearTimeout(snackbarTimer);
  snackbarTimer = setTimeout(() => {
    bar.classList.add('hidden');
    btn.onclick = null;
  }, undo ? 6500 : 2600);
}

function removeCustomApp(id) {
  const idx = state.customApps.findIndex(a => a.id === id);
  if (idx < 0) return;
  const [app] = state.customApps.splice(idx, 1);
  const blocked = state.blockedApps.delete(id);
  const until = state.appMutedUntil[id];
  delete state.appMutedUntil[id];
  if (state.expandedAppId === id) state.expandedAppId = null;
  updateSource(id);
  if (until) schedulePauseExpiry();
  savePreferences();
  showSnackbar(t('removedPrefix') + ' ' + getAppDisplayName(app) + t('removedResult'), () => {
    if (state.customApps.some(a => a.id === id || (app.proc && a.proc.toLowerCase() === app.proc.toLowerCase()))) return false;
    if (blocked) state.blockedApps.add(id);
    if (until > Date.now()) {
      state.appMutedUntil[id] = until;
      schedulePauseExpiry();
    }
    state.customApps.splice(idx, 0, app);
    updateSource(id);
  });
}

const mediaDark = window.matchMedia ? window.matchMedia('(prefers-color-scheme: dark)') : { matches: false };

function isSuppressed() {
  return state.quit || !!state.muteMode || !state.permGranted;
}

// ---------- Permission Abnormal State (#3 & #14) ----------
function togglePermissionDetails() {
  const status = document.getElementById('btnPermStatus');
  if (!state.permGranted) {
    document.getElementById('btnSysSettings').focus();
    return;
  }
  const hidden = document.getElementById('permissionHint').classList.toggle('hidden');
  status.setAttribute('aria-expanded', String(!hidden));
}

function cyclePermState() {
  state.permGranted = !state.permGranted;
  syncPermUI();
  syncMuteUI();
  if (!state.permGranted) clearToasts();
  else {
    document.getElementById('btnPermStatus').focus();
    showSnackbar(t('permRestored'));
  }
}

function syncPermUI() {
  const status = document.getElementById('btnPermStatus');
  const btn = document.getElementById('btnSysSettings');
  const granted = state.permGranted;
  status.setAttribute('aria-expanded', String(!granted));
  status.classList.toggle('needs-access', !granted);
  status.querySelector('.chevron').classList.toggle('hidden', !granted);
  document.getElementById('txtConnected').textContent = t(granted ? 'permOn' : 'permOff');
  document.getElementById('permissionText').textContent = t(granted ? 'openedSettings' : 'permissionHint');
  document.getElementById('permissionHint').classList.toggle('hidden', granted);
  btn.className = granted ? 'ctrl-btn' : 'accent-btn';
  btn.textContent = t(granted ? 'permissionToggle' : 'permEnableBtn');
}

// ---------- Sound Mode (#8) ----------
function setSoundMode(mode, idx) {
  state.soundMode = mode;
  document.getElementById('soundThumb').style.transform = `translateX(${idx * 68}px)`;
  document.querySelectorAll('[data-sound-idx]').forEach(b => {
    const active = Number(b.dataset.soundIdx) === idx;
    b.classList.toggle('active', active);
    b.setAttribute('aria-checked', String(active));
  });
  savePreferences();
}

// ---------- Theme Mode (System / Light / Dark) ----------
function setThemeMode(mode, idx) {
  state.themeMode = mode;
  document.getElementById('themeThumb').style.transform = `translateX(${idx * 100}%)`;
  document.querySelectorAll('[data-theme-idx]').forEach(b => {
    const active = Number(b.dataset.themeIdx) === idx;
    b.classList.toggle('active', active);
    b.setAttribute('aria-checked', String(active));
  });
  applyResolvedTheme();
  savePreferences();
}

function applyResolvedTheme() {
  state.isDark = state.themeMode === 'dark' || (state.themeMode === 'system' && mediaDark.matches);
  const app = document.getElementById('app');
  app.classList.toggle('apple-dark', state.isDark);
  app.classList.toggle('apple-light', !state.isDark);
  if (settingsVisible(1)) paintSliders();
}

if (mediaDark.addEventListener) {
  mediaDark.addEventListener('change', () => {
    if (state.themeMode === 'system') applyResolvedTheme();
  });
}

// ---------- Tabs (Vertical Sidebar) ----------
function settingsVisible(tab) {
  return state.tab === tab && !state.minimized && !state.quit;
}

function releaseTab(tab) {
  if (tab === 1) {
    previewInteraction.reset();
    previewStack.replaceChildren();
  } else if (tab === 2) {
    document.getElementById('appSourceList').replaceChildren();
    document.getElementById('quickAppChips').replaceChildren();
  }
}

function mountTab() {
  if (settingsVisible(1)) {
    paintSliders();
    renderPreview();
  } else if (settingsVisible(2)) mountAppSources();
}

function switchTab(idx) {
  const changed = idx !== state.tab;
  if (changed) releaseTab(state.tab);
  state.tab = idx;
  const thumb = document.getElementById('navThumb');
  if (thumb) thumb.style.transform = `translateY(${idx * 38}px)`;
  document.querySelectorAll('.nav-item').forEach(b => {
    const active = Number(b.dataset.tab) === idx;
    b.classList.toggle('active', active);
    b.setAttribute('aria-selected', String(active));
  });
  [0, 1, 2].forEach(i => {
    const sec = document.getElementById('tab' + i);
    sec.classList.toggle('hidden', i !== idx);
    if (i === idx) {
      sec.classList.remove('tab-enter');
      void sec.offsetWidth;
      sec.classList.add('tab-enter');
    }
  });
  if (changed) mountTab();
  syncSectionTitle();
  document.getElementById('btnReset').classList.toggle('hidden', idx !== 1);
}

// ---------- Global Timed Mute Menu (#5) ----------
function toggleMuteMenu(e) {
  e.stopPropagation();
  const menu = document.getElementById('muteMenu');
  const pill = document.getElementById('mutePill');
  const open = menu.classList.contains('hidden');
  closeAllPopovers();
  if (!open) return;
  const rect = pill.getBoundingClientRect();
  menu.style.left = Math.max(8, Math.min(rect.left, window.innerWidth - 212)) + 'px';
  menu.classList.remove('hidden');
  menu.style.top = Math.max(8, Math.min(rect.bottom + 6, innerHeight - menu.offsetHeight - 8)) + 'px';
  pill.setAttribute('aria-expanded', 'true');
  menu.querySelector('[role=menuitem]:not(.hidden)').focus();
}

document.getElementById('muteMenu').addEventListener('keydown', e => {
  if (e.key === 'Escape' || e.key === 'Tab') {
    closeAllPopovers();
    document.getElementById('mutePill').focus();
    return;
  }
  if (!['ArrowDown', 'ArrowUp'].includes(e.key)) return;
  e.preventDefault();
  const choices = [...e.currentTarget.querySelectorAll('button:not(.hidden)')];
  const next = choices.indexOf(document.activeElement) + (e.key === 'ArrowDown' ? 1 : -1);
  choices[(next + choices.length) % choices.length].focus();
});

// Pause deadlines are wall-clock times. Never poll while alerts are active.
let pauseTimer;
function schedulePauseExpiry() {
  clearTimeout(pauseTimer);
  pauseTimer = null;
  if (state.quit) return;
  let next = state.muteUntil || Infinity;
  for (const until of Object.values(state.appMutedUntil)) next = Math.min(next, until);
  if (Number.isFinite(next)) {
    pauseTimer = setTimeout(expirePauses, Math.min(2147483647, Math.max(0, next - Date.now())));
  }
}

function expirePauses() {
  if (state.quit) return;
  const now = Date.now();
  let changed = false;
  for (const [id, until] of Object.entries(state.appMutedUntil)) {
    if (until > now) continue;
    delete state.appMutedUntil[id];
    updateSource(id);
    changed = true;
  }
  if (state.muteUntil && state.muteUntil <= now) setMuteMode(null);
  else {
    schedulePauseExpiry();
    if (changed) savePreferences();
  }
}

document.addEventListener('visibilitychange', () => {
  if (!document.hidden) expirePauses();
});
window.addEventListener('focus', expirePauses);

function setMuteMode(mode) {
  if (document.getElementById('muteMenu').contains(document.activeElement)) document.getElementById('mutePill').focus();
  state.muteUntil = mode === '1h' ? Date.now() + 3600000 :
    mode === 'today' ? new Date().setHours(24, 0, 0, 0) : 0;
  state.muteMode = mode;
  schedulePauseExpiry();
  document.getElementById('muteMenu').classList.add('hidden');
  document.getElementById('mutePill').setAttribute('aria-expanded', 'false');
  syncMuteUI();
  if (isSuppressed()) clearToasts();
  savePreferences();
}

function syncMuteUI() {
  const pill = document.getElementById('mutePill');
  const dot = document.getElementById('muteDot');
  const txt = document.getElementById('muteText');
  const trayDot = document.getElementById('trayStatusDot');
  const trayMuteItem = document.getElementById('trayMuteItem');
  const sampleBtn = document.getElementById('btnSample');
  const resumeOpt = document.getElementById('muteOptResume');

  const muted = !!state.muteMode;
  const suppressed = isSuppressed();
  pill.classList.toggle('is-muted', muted && state.permGranted);
  pill.classList.toggle('needs-access', !state.permGranted);
  dot.style.background = !state.permGranted ? 'var(--red)' : muted ? 'var(--amber)' : 'var(--accent)';
  txt.textContent = !state.permGranted ? t('permOff') :
    state.muteUntil ? t('pauseUntil') + new Date(state.muteUntil).toTimeString().slice(0, 5) :
    muted ? t('mutedUntil') : t('normal');
  ['1h', 'today', 'untilOff'].forEach((mode, i) => {
    document.querySelectorAll('#muteMenu button')[i].setAttribute('aria-current', String(state.muteMode === mode));
  });
  pill.setAttribute('aria-label', txt.textContent + ' · ' + t('pauseMenu'));

  if (resumeOpt) resumeOpt.classList.toggle('hidden', !muted);
  trayDot.style.background = dot.style.background;
  trayMuteItem.textContent = muted ? t('trayMuteOff') : t('trayMuteOn');
  sampleBtn.classList.toggle('is-suppressed', suppressed);
  sampleBtn.title = suppressed ? t(!state.permGranted ? 'whisperNoPerm' : 'whisperMuted') : t('sample');
}

function flipSwitch(btn) {
  const on = btn.getAttribute('aria-checked') !== 'true';
  btn.setAttribute('aria-checked', String(on));
}

// ---------- Position & Custom Picker ----------
function onPosChange() {
  if (document.getElementById('posSelect').value === 'custom') {
    startPositionPicker();
    return;
  }
  state.position = document.getElementById('posSelect').value;
  applyToastPosition();
  savePreferences();
  if (!isSuppressed()) showLiveAdjustmentToast(t('posUpdated'));
}

function applyToastPosition() {
  const layer = document.getElementById('toastLayer');
  layer.className = 'toast-layer pos-' + state.position;
  if (state.position === 'custom') {
    const width = Number(document.getElementById('slWidth').value);
    layer.style.left = Math.max(12, Math.min(innerWidth - width - 12, state.customCoords.x)) + 'px';
    const top = Math.max(12, Math.min(innerHeight - 80, state.customCoords.y));
    layer.style.top = top + 'px';
    layer.classList.toggle('expand-up', top > (innerHeight - 54) / 2);
    layer.style.right = 'auto';
    layer.style.bottom = 'auto';
  } else {
    layer.style.left = '';
    layer.style.top = '';
    layer.style.right = '';
    layer.style.bottom = '';
  }
}

window.addEventListener('resize', () => {
  if (state.position === 'custom') applyToastPosition();
  layoutStack(previewStack);
  layoutStack(popupStack);
  closeAllPopovers();
});

function startPositionPicker() {
  const overlay = document.getElementById('pickerOverlay');
  const ghost = document.getElementById('pickerGhost');
  ghost.style.width = document.getElementById('slWidth').value + 'px';
  applyCardOpacity(ghost, document.getElementById('slOpacity').valueAsNumber);
  overlay.classList.remove('hidden');
}

function movePickerGhost(e) {
  const ghost = document.getElementById('pickerGhost');
  ghost.style.left = e.clientX + 'px';
  ghost.style.top = e.clientY + 'px';
}

function confirmCustomPos(e) {
  state.position = 'custom';
  const w = Number(document.getElementById('slWidth').value);
  state.customCoords = {
    x: Math.max(12, Math.min(window.innerWidth - w - 12, e.clientX - w / 2)),
    y: Math.max(12, Math.min(window.innerHeight - 68, e.clientY - 26))
  };
  document.getElementById('pickerOverlay').classList.add('hidden');
  applyToastPosition();
  if (!isSuppressed()) showLiveAdjustmentToast(t('posSet'));
  savePreferences();
}

window.addEventListener('keydown', (e) => {
  if (e.key === 'Escape') {
    document.getElementById('posSelect').value = state.position;
    document.getElementById('pickerOverlay').classList.add('hidden');
    closeAllPopovers();
  }
});

function setDisplayTarget(target, idx) {
  state.displayTarget = target;
  document.getElementById('displayThumb').style.transform = `translateX(${idx * 68}px)`;
  document.querySelectorAll('[data-display-idx]').forEach(b => {
    const active = Number(b.dataset.displayIdx) === idx;
    b.classList.toggle('active', active);
    b.setAttribute('aria-checked', String(active));
  });
  savePreferences();
}

function onHideBodyToggle(btn) {
  flipSwitch(btn);
  state.hideBody = btn.getAttribute('aria-checked') === 'true';
  refreshToasts();
  if (!isSuppressed() && state.toasts.length === 0) {
    spawnToast(t('liveBody'), t('liveApp'), 'wechat', false, 'preview', t('liveSender'));
  }
  savePreferences();
}

function setMaxStack(count, idx) {
  state.maxStack = count;
  renderPreview();
  document.getElementById('stackThumb').style.transform = `translateX(${idx * 45.33}px)`;
  document.querySelectorAll('[data-stack-idx]').forEach(b => {
    const active = Number(b.dataset.stackIdx) === idx;
    b.classList.toggle('active', active);
    b.setAttribute('aria-checked', String(active));
  });
  while (state.toasts.length > state.maxStack) {
    removeToast(state.toasts[0].id, true);
  }
  fillSampleStack();
  syncToastStack();
  savePreferences();
}

// ---------- Appearance Controls (Live at Real Popup Position, Background-Only Opacity #18) ----------
function setCardDensity(single, idx) {
  state.singleLine = single;
  document.getElementById('styleThumb').style.transform = `translateX(${idx * 68}px)`;
  document.querySelectorAll('[data-style-idx]').forEach(b => {
    const active = Number(b.dataset.styleIdx) === idx;
    b.classList.toggle('active', active);
    b.setAttribute('aria-checked', String(active));
  });
  refreshToasts();
  renderPreview();
  savePreferences();
}

function applyCardOpacity(target, value) {
  target.style.setProperty('--card-bg-alpha', value / 100);
  target.classList.toggle('needs-blur', value < 90);
  if (value < 90) target.style.setProperty('--card-blur', value < 75 ? '14px' : '6px');
  else target.style.removeProperty('--card-blur');
}

function paintSlider(input) {
  const value = input.valueAsNumber;
  const unit = input.id === 'slWidth' ? ' px' : input.id === 'slOpacity' ? '%' : state.lang === 'zh' ? ' 秒' : ' s';
  const output = value + unit;
  document.getElementById(input.id.replace('sl', 'out')).textContent = output;
  input.setAttribute('aria-valuetext', output);
  const pct = (value - input.min) / (input.max - input.min) * 100;
  const rest = state.isDark ? '#39393D' : '#D1D1D6';
  input.style.background = 'linear-gradient(to right, var(--blue) ' + pct + '%, ' + rest + ' ' + pct + '%) padding-box';
}

function paintSliders() {
  document.querySelectorAll('.apple-slider').forEach(paintSlider);
}

function onSliderInput(input) {
  paintSlider(input);
  const value = input.valueAsNumber;
  if (input.id === 'slDuration') {
    updateSummary(value);
  } else if (input.id === 'slOpacity') {
    applyCardOpacity(previewStack, value);
    if (state.toasts.length) applyCardOpacity(popupStack, value);
  } else {
    if (state.position === 'custom') applyToastPosition();
    previewStack.style.width = value + 'px';
    layoutStack(previewStack);
    if (state.toasts.length) {
      popupStack.style.width = value + 'px';
      layoutStack(popupStack);
    }
  }
}

function onSliderCommit() {
  savePreferences();
}

function appearanceValues() {
  return {
    themeMode: state.themeMode, singleLine: state.singleLine, maxStack: state.maxStack,
    width: Number(document.getElementById('slWidth').value),
    opacity: Number(document.getElementById('slOpacity').value),
    duration: Number(document.getElementById('slDuration').value)
  };
}

function renderPreview() {
  if (!settingsVisible(1)) return;
  const { width, opacity, duration, singleLine, maxStack } = appearanceValues();
  const stack = previewStack;
  stack.style.width = width + 'px';
  applyCardOpacity(stack, opacity);
  stack.dataset.count = maxStack;
  stack.classList.toggle('single', singleLine);
  // Keep the same nodes during slider drags. Rebuild only after a language change.
  if (stack.lang !== state.lang) {
    stack.lang = state.lang;
    stack.replaceChildren();
  }
  while (stack.children.length > maxStack) stack.lastElementChild.remove();
  const demos = t('demos');
  for (let i = 0; i < maxStack; i++) {
    const [icon, app, body, , sender] = demos[i + 2];
    if (!stack.children[i]) stack.appendChild(createCard(icon, app, false));
    setCardText(stack.children[i], app, sender, body, shouldHideBody(icon), singleLine);
  }
  layoutStack(stack);
  updateSummary(duration);
}

function updateSummary(duration) {
  const { maxStack } = state;
  document.getElementById('previewSummary').textContent = state.lang === 'zh'
    ? maxStack + ' 条 · ' + duration + ' 秒'
    : maxStack + (maxStack === 1 ? ' alert' : ' alerts') + ' · ' + duration + ' s';
}

function applyAppearance(values) {
  const themeIndex = ['system', 'light', 'dark'].indexOf(values.themeMode);
  const count = [1, 2, 3].includes(values.maxStack) ? values.maxStack : 1;
  for (const name of ['Width', 'Opacity', 'Duration']) {
    const value = values[name.toLowerCase()];
    const input = document.getElementById('sl' + name);
    if (Number.isFinite(value)) input.value = value;
  }
  setThemeMode(themeIndex < 0 ? 'system' : values.themeMode, Math.max(0, themeIndex));
  setCardDensity(values.singleLine === true, values.singleLine === true ? 0 : 1);
  setMaxStack(count, count - 1);
  if (state.position === 'custom') applyToastPosition();
}

function resetAppearanceDefaults() {
  const previous = appearanceValues();
  applyAppearance(DEFAULTS);
  showSnackbar(t('resetDone'), () => applyAppearance(previous));
}

function syncToastYield() {
  const layer = document.getElementById('toastLayer');
  if (!layer) return;
  const trayOpen = !document.getElementById('trayMenu').classList.contains('hidden');
  const recentOpen = !document.getElementById('recentPopover').classList.contains('hidden');
  layer.classList.toggle('is-yielding', trayOpen || recentOpen);
}

// ---------- Minimize, Tray Recent Messages (#2), Quit & Relaunch (#15) ----------
// A double-click fires two click events before dblclick. Defer only mouse clicks.
const TRAY_CLICK_DELAY = 400;
let trayClickTimer;
function cancelTrayClick() {
  clearTimeout(trayClickTimer);
  trayClickTimer = undefined;
}
document.getElementById('trayBtn').addEventListener('mousedown', e => {
  // Cancel on the second press even if the user holds it past the delay.
  if (e.detail === 2 || e.button !== 0) cancelTrayClick();
});
window.addEventListener('blur', cancelTrayClick);
window.addEventListener('pagehide', cancelTrayClick);

function closeAllPopovers() {
  cancelTrayClick();
  document.getElementById('trayMenu').classList.add('hidden');
  dismissRecentList();
  document.getElementById('muteMenu').classList.add('hidden');
  document.getElementById('toastCtxMenu').classList.add('hidden');
  state.ctxToastItem = null;
  popupInteraction.update();
  document.getElementById('mutePill').setAttribute('aria-expanded', 'false');
  syncToastYield();
}

const settingsWindow = document.getElementById('gmsgWindow');
let minimizeTimer;
function minimizeToTray() {
  if (state.minimized) return;
  closeAllPopovers();
  state.minimized = true;
  settingsWindow.inert = true;
  settingsWindow.classList.add('is-minimized');
  document.getElementById('trayBtn').focus({ preventScroll: true });
  // Let the outgoing transition finish before discarding the visible view.
  minimizeTimer = setTimeout(() => {
    settingsWindow.classList.add('hidden');
    releaseTab(state.tab);
  }, window.matchMedia('(prefers-reduced-motion: reduce)').matches ? 0 : 270);
}

function restoreFromTray() {
  cancelTrayClick();
  const activeTab = document.querySelector('.nav-item[aria-selected="true"]');
  if (!state.minimized && !state.quit) {
    activeTab?.focus({ preventScroll: true });
    return;
  }
  clearTimeout(minimizeTimer);
  state.quit = state.minimized = false;
  settingsWindow.inert = false;
  const released = settingsWindow.classList.contains('hidden');
  settingsWindow.classList.remove('hidden');
  // A tray action can change a rule during the outgoing transition.
  mountTab();
  if (released) void settingsWindow.offsetWidth;
  settingsWindow.classList.remove('is-minimized');
  activeTab?.focus({ preventScroll: true });
}

function quitApp() {
  state.quit = true;
  clearTimeout(minimizeTimer);
  schedulePauseExpiry();
  clearToasts();
  closeAllPopovers();
  releaseTab(state.tab);
  settingsWindow.classList.add('hidden');
  document.getElementById('trayDock').classList.add('hidden');
  document.getElementById('quitOverlay').classList.remove('hidden');
  document.getElementById('btnRelaunch').focus();
}

function relaunchApp() {
  document.getElementById('quitOverlay').classList.add('hidden');
  document.getElementById('trayDock').classList.remove('hidden');
  restoreFromTray();
  expirePauses();
}

function onTrayClick(e) {
  e.stopPropagation();
  cancelTrayClick();
  if (e.detail === 0) {
    toggleRecentPopover();
  } else if (e.detail === 1) {
    trayClickTimer = setTimeout(toggleRecentPopover, TRAY_CLICK_DELAY);
  }
}

function onTrayDoubleClick(e) {
  e.stopPropagation();
  closeAllPopovers();
  restoreFromTray();
}

function toggleRecentPopover() {
  const pop = document.getElementById('recentPopover');
  const willOpen = pop.classList.contains('hidden');
  closeAllPopovers();
  if (willOpen && !state.quit) {
    renderRecentList();
    pop.classList.remove('hidden');
    document.getElementById('trayBtn').setAttribute('aria-expanded', 'true');
    syncToastYield();
  }
}

function dismissRecentList() {
  const pop = document.getElementById('recentPopover');
  if (pop.classList.contains('hidden')) return;
  pop.classList.add('hidden');
  document.getElementById('trayBtn').setAttribute('aria-expanded', 'false');
  document.getElementById('recentList').replaceChildren();
}

function closeRecentPopover() {
  dismissRecentList();
  syncToastYield();
}

function onTrayContextMenu(e) {
  e.preventDefault();
  e.stopPropagation();
  const menu = document.getElementById('trayMenu');
  const willOpen = menu.classList.contains('hidden');
  closeAllPopovers();
  if (willOpen) {
    menu.classList.remove('hidden');
    syncToastYield();
  }
}

function closeTrayMenu() {
  document.getElementById('trayMenu').classList.add('hidden');
  syncToastYield();
}

function pushRecentMessage(item) {
  if (item.isSystem || item.kind !== 'app') return;
  state.recentMessages.unshift({
    id: item.id,
    iconKey: item.iconKey,
    app: item.app,
    body: item.displayRaw,
    time: new Date().toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })
  });
  if (state.recentMessages.length > 8) state.recentMessages.pop();
  syncTrayBadge();
  if (!document.getElementById('recentPopover').classList.contains('hidden')) {
    renderRecentList();
  }
}

function syncTrayBadge() {
  const badge = document.getElementById('trayBadge');
  const n = state.recentMessages.length;
  badge.textContent = n > 9 ? '9+' : String(n);
  badge.classList.toggle('hidden', n === 0);
}

function renderRecentList() {
  const list = document.getElementById('recentList');
  if (!list) return;
  if (state.recentMessages.length === 0) {
    list.innerHTML = `<div class="py-5 text-center text-xs" style="color: var(--ink-tertiary);">${t('recentEmpty')}</div>`;
    return;
  }
  list.innerHTML = '';
  state.recentMessages.forEach(m => {
    const row = document.createElement('button');
    row.className = 'w-full flex items-center gap-2.5 p-2 rounded-lg text-left cursor-pointer border-0 bg-transparent transition';
    row.style.color = 'var(--ink-primary)';
    const bodyTxt = shouldHideBody(m.iconKey) ? t('hiddenPreview') : m.body;
    row.innerHTML = `
      ${renderAppIconMarkup(m.iconKey, m.app, 'w-5 h-5')}
      <div class="min-w-0 flex-1">
        <div class="flex items-center justify-between gap-2">
          <span class="text-xs font-medium truncate" style="color: var(--ink-heading);">${m.app}</span>
          <span class="text-[11px] tabular-nums flex-shrink-0" style="color: var(--ink-tertiary);">${m.time}</span>
        </div>
        <div class="text-xs truncate" style="color: var(--ink-secondary);">${bodyTxt}</div>
      </div>
    `;
    row.onclick = () => {
      state.recentMessages = state.recentMessages.filter(x => x.id !== m.id);
      syncTrayBadge();
      closeRecentPopover();
      showSnackbar(`${t('jumpedTo')} ${m.app}`, false);
    };
    list.appendChild(row);
  });
}

function clearRecentMessages() {
  state.recentMessages = [];
  syncTrayBadge();
  renderRecentList();
}

document.addEventListener('click', (e) => {
  if (!e.target.closest('#trayMenu') && !e.target.closest('#trayBtn') &&
      !e.target.closest('#recentPopover') && !e.target.closest('#muteMenu') &&
      !e.target.closest('#mutePill') && !e.target.closest('#toastCtxMenu')) {
    closeAllPopovers();
  }
});

// ---------- Toast Right-Click Context Menu (#1) ----------
function openToastCtxMenu(e, item) {
  e.preventDefault();
  e.stopPropagation();
  if (item.isSystem) {
    removeToast(item.id, false);
    return;
  }
  const menu = document.getElementById('toastCtxMenu');
  closeAllPopovers();
  state.ctxToastItem = item;
  const x = Math.min(e.clientX, window.innerWidth - 180);
  const y = Math.min(e.clientY, window.innerHeight - 90);
  menu.style.left = x + 'px';
  menu.style.top = y + 'px';
  menu.classList.remove('hidden');
  popupInteraction.update();
}

function ctxActionMute1h() {
  const item = state.ctxToastItem;
  closeAllPopovers();
  if (!item) return;
  state.appMutedUntil[item.iconKey] = Date.now() + 3600 * 1000;
  removeToast(item.id, false);
  updateSource(item.iconKey);
  schedulePauseExpiry();
  showSnackbar(`${item.app} · ${t('mutedAppMsg')}`, false);
  savePreferences();
}

function ctxActionBlockApp() {
  const item = state.ctxToastItem;
  closeAllPopovers();
  if (!item) return;
  state.blockedApps.add(item.iconKey);
  const matched = state.customApps.find(a => a.id === item.iconKey);
  if (matched) matched.enabled = false;
  else {
    const demo = lang => I18N[lang].demos.find(([id]) => id === item.iconKey)?.[1] || item.app;
    state.customApps.push({ id: item.iconKey, zh: demo('zh'), en: demo('en'), proc: '', enabled: false, hideBody: false });
  }
  removeToast(item.id, false);
  updateSource(item.iconKey);
  showSnackbar(`${item.app} · ${t('blockedAppMsg')}`, false);
  savePreferences();
}

// ---------- Toasts (Click-to-Jump #1, Coalescing #6, Unread History #2, Bg-Only Opacity #18) ----------


function shouldHideBody(iconKey) {
  if (state.hideBody) return true;
  const appObj = state.customApps.find(a => a.id === iconKey);
  return !!(appObj && appObj.hideBody);
}

function isAppBlockedOrMuted(iconKey) {
  if (iconKey === 'gmsg') return false;
  if (state.blockedApps.has(iconKey) || isAppMutedNow(iconKey)) return true;
  const appObj = state.customApps.find(a => a.id === iconKey);
  if (appObj && !appObj.enabled) return true;
  return false;
}

function handleSampleClick() {
  if (isSuppressed()) {
    const pill = document.getElementById('mutePill');
    pill.classList.remove('pill-pulse');
    void pill.offsetWidth;
    pill.classList.add('pill-pulse');

    showSnackbar(t(!state.permGranted ? 'whisperNoPerm' : 'whisperMuted'));
    if (!state.permGranted) {
      restoreFromTray();
      switchTab(0);
      document.getElementById('btnSysSettings').focus();
    }
    return;
  }
  if (spawnToast()) fillSampleStack();
}

function showLiveAdjustmentToast(msg, appName, iconKey) {
  const existing = state.toasts.find(t => t.id === state.livePreviewToastId);
  if (existing && !iconKey) {
    restartGroupClock();
    if (msg) {
      existing.displayRaw = msg;
      existing.sender = undefined;
      refreshToasts();
    }
    return;
  }
  const item = spawnToast(msg || t('liveBody'), appName || t('liveApp'), iconKey || 'wechat', true, 'preview', msg ? undefined : t('liveSender'));
  if (item) state.livePreviewToastId = item.id;
}

const popupStack = document.getElementById('popupStack');
const OPEN_DELAY = 180;
const CLOSE_DELAY = 300;
const MIN_AFTER_READING = 1500;
const MAX_ACTIVE_TIME = 20000;
const groupClock = { remaining: 0, budget: MAX_ACTIVE_TIME, started: null, timer: null };
const pendingToasts = [];
let exitTimer;

// Only time spent visible and unattended consumes either countdown.
function pauseGroupClock() {
  if (groupClock.started === null) return;
  clearTimeout(groupClock.timer);
  popupStack.style.setProperty('--bar-state', 'paused');
  const elapsed = performance.now() - groupClock.started;
  groupClock.remaining -= elapsed;
  groupClock.budget -= elapsed;
  groupClock.started = null;
}

function resumeGroupClock() {
  if (!state.toasts.length || popupInteraction.held || groupClock.started !== null) return;
  const time = Math.max(0, Math.min(groupClock.remaining, groupClock.budget));
  const barDuration = Math.min(2000, Number(document.getElementById('slDuration').value) * 1000);
  popupStack.style.setProperty('--bar-duration', barDuration + 'ms');
  popupStack.style.setProperty('--bar-delay', (time - barDuration) + 'ms');
  popupStack.style.removeProperty('--bar-state');
  popupStack.classList.remove('counting');
  void popupStack.offsetWidth;
  popupStack.classList.add('counting');
  groupClock.started = performance.now();
  groupClock.timer = setTimeout(() => {
    for (const item of state.toasts) pushRecentMessage(item);
    fadeGroup();
  }, time);
}

function restartGroupClock() {
  pauseGroupClock();
  groupClock.remaining = Number(document.getElementById('slDuration').value) * 1000;
  resumeGroupClock();
}

function releaseGroup(read) {
  // Hold incoming alerts until the user has finished interacting with the stack.
  for (const send of pendingToasts.splice(0)) send();
  if (read) {
    pauseGroupClock();
    groupClock.remaining = Math.max(groupClock.remaining, MIN_AFTER_READING);
  }
  resumeGroupClock();
}

function bindStackInteraction(stack, live = false) {
  let openTimer, closeTimer, animationTimer;
  let held = false;
  let read = false;

  function expand() {
    openTimer = null;
    read = true;
    if (stack.classList.contains('expanded')) return;
    stack.classList.add('expanded', 'is-opening');
    if (live) refreshToasts();
    else layoutStack(stack);
    animationTimer = setTimeout(() => stack.classList.remove('is-opening'), 250);
  }

  function reset() {
    clearTimeout(openTimer);
    clearTimeout(closeTimer);
    clearTimeout(animationTimer);
    openTimer = closeTimer = animationTimer = null;
    stack.classList.remove('expanded', 'is-opening');
    if (read && live) refreshToasts();
    if (!live) stack.parentElement.style.removeProperty('--panel-height');
    held = read = false;
  }

  function update() {
    if (!stack.children.length || stack.inert) return;
    const focused = stack.matches(':focus-within');
    const menuOpen = live && !document.getElementById('toastCtxMenu').classList.contains('hidden');
    const inside = stack.matches(':hover') || focused || menuOpen;
    if (inside) {
      clearTimeout(closeTimer);
      closeTimer = null;
      if (!held && live) pauseGroupClock();
      held = true;
      if (focused) {
        clearTimeout(openTimer);
        expand();
      } else if (!read && !openTimer) {
        openTimer = setTimeout(expand, OPEN_DELAY);
      }
      return;
    }

    if (!held || closeTimer) return;
    clearTimeout(openTimer);
    openTimer = null;
    closeTimer = setTimeout(() => {
      const finishedReading = read;
      reset();
      if (live) releaseGroup(finishedReading);
    }, read ? CLOSE_DELAY : 0);
  }

  stack.addEventListener('mouseenter', update);
  stack.addEventListener('mouseleave', update);
  stack.addEventListener('focusin', update);
  stack.addEventListener('focusout', () => queueMicrotask(update));
  return { get held() { return held; }, update, reset };
}

const popupInteraction = bindStackInteraction(popupStack, true);
const previewStack = document.getElementById('previewStack');
const previewInteraction = bindStackInteraction(previewStack);

// Measure only on layout changes, never in an animation loop. The front
// card remains anchored while other cards clear each variable-height body.
function layoutStack(stack) {
  if (!stack.classList.contains('expanded')) return;
  let height = 0;
  for (const card of stack.children) {
    card.style.setProperty('--offset', height + 'px');
    height += card.offsetHeight + 8;
  }
  const first = stack.firstElementChild;
  if (!first) return;
  stack.style.setProperty('--expanded-reach', (first.offsetHeight + 8 - height) + 'px');
  if (stack === previewStack) {
    stack.parentElement.style.setProperty('--panel-height', (stack.offsetTop + height + 5) + 'px');
  }
}

// Keep the sender separate from the message so truncation and privacy
// behave the same in the settings preview and in live cards.
function setCardText(el, app, sender, body, hidden, singleLine, count = 1, history = null) {
  const multiple = count > 1;
  const inline = singleLine && !(multiple && history);
  const source = !hidden && sender ? sender : app;
  const label = singleLine ? source : app;
  const header = multiple && !inline ? label + ' · ' + count + ' ' + t('mergedSuffix') : label;
  const prefix = !hidden && !singleLine && sender ? sender + (state.lang === 'zh' ? '：' : ': ') : '';
  let text = hidden ? t('hiddenPreview') : prefix + body;
  if (multiple && inline) text = count + ' · ' + text;
  if (!hidden && multiple && history) text = [...history.map(line => prefix + line), text].join('\n');

  const title = el.querySelector('.toast-sub');
  const message = el.querySelector('.toast-body');
  title.parentElement.classList.toggle('inline-sender', inline);
  if (title.textContent !== header) title.textContent = header;
  if (message.textContent !== text) message.textContent = text;
}

function refreshToasts() {
  const expanded = popupStack.classList.contains('expanded');
  for (const item of state.toasts) {
    const hidden = !item.isSystem && shouldHideBody(item.iconKey);
    setCardText(item.el, item.app, item.sender, item.displayRaw, hidden, state.singleLine,
      item.count, expanded ? item.previous : null);
  }
  layoutStack(popupStack);
}

function resetGroup() {
  pauseGroupClock();
  groupClock.budget = MAX_ACTIVE_TIME;
  popupStack.classList.remove('counting');
  popupInteraction.reset();
  state.ctxToastItem = null;
  state.toasts = [];
  state.livePreviewToastId = null;
}

function fadeGroup() {
  resetGroup();
  popupStack.classList.add('is-leaving');
  popupStack.inert = true;
  exitTimer = setTimeout(clearToasts, 160);
  releaseGroup(false);
}

function clearToasts() {
  resetGroup();
  pendingToasts.length = 0;
  clearTimeout(exitTimer);
  popupStack.replaceChildren();
  popupStack.classList.remove('is-leaving');
  popupStack.inert = false;
  popupStack.dataset.count = 0;
}

// The folded edges must each have a readable example on hover. Only fill
// unused slots, and never turn these extra examples into missed alerts.
function fillSampleStack() {
  if (state.toasts.at(-1)?.kind !== 'sample') return;
  for (const [icon, app, body, , sender] of t('demos')) {
    if (state.toasts.length >= state.maxStack) break;
    if (isAppBlockedOrMuted(icon) || state.toasts.some(item => item.iconKey === icon)) continue;
    spawnToast(body, app, icon, false, 'filler', sender);
  }
}

function syncToastStack() {
  if (!state.toasts.length) return;
  clearTimeout(exitTimer);
  popupStack.classList.remove('is-leaving');
  popupStack.inert = false;
  popupStack.dataset.count = state.toasts.length;
  popupStack.style.width = document.getElementById('slWidth').value + 'px';
  applyCardOpacity(popupStack, document.getElementById('slOpacity').valueAsNumber);
  // Keep the newest card anchored as the others spread toward the screen interior.
  const cards = state.toasts.slice().reverse().map(item => item.el);
  for (const child of [...popupStack.children]) {
    if (!cards.includes(child)) child.remove();
  }
  cards.forEach((card, i) => {
    if (popupStack.children[i] !== card) popupStack.insertBefore(card, popupStack.children[i] || null);
  });
  layoutStack(popupStack);
}

function createCard(iconKey, app, interactive) {
  const el = document.createElement('div');
  el.className = 'notif-card';
  el.innerHTML = renderAppIconMarkup(iconKey, app) +
    '<div class="min-w-0 flex-1"><div class="toast-sub text-xs truncate"></div>' +
    '<div class="toast-body text-[13px] font-medium truncate"></div></div>';
  if (interactive) {
    const close = document.createElement('button');
    close.className = 'toast-close';
    close.setAttribute('aria-label', t('dismissAria') + ' · ' + app);
    close.textContent = '×';
    el.prepend(close);
  }
  return el;
}

function spawnToast(customBody, customApp, customIconKey, bypassAppFilter = false, kind = customBody ? 'app' : 'sample', sender) {
  const extraSample = kind === 'filler';
  if (isSuppressed()) return null;
  if (!extraSample && popupInteraction.held) {
    pendingToasts.push(customBody
      ? () => spawnToast(customBody, customApp, customIconKey, bypassAppFilter, kind, sender)
      : handleSampleClick);
    if (pendingToasts.length > state.maxStack) pendingToasts.shift();
    return null;
  }
  state.seq++;
  const demos = t('demos');
  let iconKey, app, rawMsg, conversation;
  if (customBody) {
    app = customApp || 'GMsg';
    iconKey = customIconKey || (app === 'GMsg' ? 'gmsg' : resolveIconKey(app));
    rawMsg = customBody;
  } else {
    // Pick next non-blocked demo alert if possible
    for (let tries = 0; tries < demos.length; tries++) {
      const cand = demos[state.nextDemo];
      state.nextDemo = (state.nextDemo + 1) % demos.length;
      if (!isAppBlockedOrMuted(cand[0])) {
        [iconKey, app, rawMsg, conversation, sender] = cand;
        break;
      }
    }
    if (!iconKey) {
      showSnackbar(t('whisperMuted'), false);
      return null;
    }
    // A position preview is not part of the test conversation.
    for (let i = state.toasts.length - 1; i >= 0; i--) {
      if (state.toasts[i].kind === 'preview') detachToast(state.toasts[i].id);
    }
  }

  if (!bypassAppFilter && isAppBlockedOrMuted(iconKey)) return null;

  const isSystem = iconKey === 'gmsg';
  // Test batches have a separate cursor so filler cards cannot skip a message.
  if (!isSystem && !bypassAppFilter) {
    const sameActive = state.toasts.find(x => x.iconKey === iconKey && x.app === app &&
      ((kind === 'sample' && x.kind === 'filler') || (x.kind === kind && x.conversation === conversation)));
    if (sameActive?.kind === 'filler') {
      detachToast(sameActive.id);
    } else if (sameActive) {
      sameActive.count++;
      // References to at most two earlier synthetic messages, scoped to this card.
      const previous = sameActive.previous ??= [];
      if (previous.length === 2) previous.shift();
      previous.push(sameActive.displayRaw);
      sameActive.sender = sender;
      sameActive.displayRaw = rawMsg;
      refreshToasts();
      restartGroupClock();
      sameActive.el.classList.remove('pill-pulse');
      void sameActive.el.offsetWidth;
      sameActive.el.classList.add('pill-pulse');
      state.toasts.splice(state.toasts.indexOf(sameActive), 1);
      state.toasts.push(sameActive);
      syncToastStack();
      return sameActive;
    }
  }

  while (state.toasts.length >= state.maxStack) {
    detachToast(state.toasts[0].id, true);
  }

  const el = createCard(iconKey, app, true);
  setCardText(el, app, sender, rawMsg, !isSystem && shouldHideBody(iconKey), state.singleLine);
  if (!extraSample) {
    el.classList.add('toast-enter');
    el.addEventListener('animationend', () => el.classList.remove('toast-enter'), { once: true });
  }

  const item = {
    id: state.seq,
    iconKey,
    app,
    sender,
    conversation,
    kind,
    displayRaw: rawMsg,
    count: 1,
    isSystem,
    born: Date.now(),
    el
  };

  el.querySelector('.toast-close').addEventListener('click', (e) => {
    e.stopPropagation();
    removeToast(item.id, false);
  });
  // #1 Left-click opens source app / conversation
  el.addEventListener('click', () => {
    if (Date.now() - item.born < 300) return;
    removeToast(item.id, false);
    if (!item.isSystem) {
      showSnackbar(`${t('jumpedTo')} ${item.app}`, false);
    }
  });
  // #1 Right-click opens mute/block context menu
  el.addEventListener('contextmenu', (e) => openToastCtxMenu(e, item));

  if (extraSample) state.toasts.unshift(item);
  else state.toasts.push(item);
  syncToastStack();
  if (!extraSample) restartGroupClock();
  return item;
}

// Replacing an item at capacity is not the end of the group's time budget.
function detachToast(id, recordMissed = false) {
  const idx = state.toasts.findIndex(t => t.id === id);
  if (idx === -1) return false;
  const [item] = state.toasts.splice(idx, 1);
  if (state.livePreviewToastId === id) state.livePreviewToastId = null;
  if (recordMissed) pushRecentMessage(item);
  return true;
}

function removeToast(id, recordMissed = false) {
  if (!detachToast(id, recordMissed)) return;
  if (state.toasts.length) {
    syncToastStack();
  } else {
    fadeGroup();
  }
}

// Only preferences belong in storage. Toast contents, recent items and simulated
// Windows permission state are intentionally scoped to the current page.
const PREF_KEY = 'gmsg.design.v0.3.0.preferences';
let initializing = true;
let saveTimer;
let hintTimer;

function saveHint(key) {
  const el = document.getElementById('saveHint');
  clearTimeout(hintTimer);
  el.textContent = (key === 'saved' ? '✓ ' : '') + t(key);
  el.className = key === 'unsaved' ? 'warning' : key;
  if (key !== 'unsaved') hintTimer = setTimeout(() => {
    el.textContent = '';
    el.className = '';
  }, key === 'saved' ? 1800 : 3500);
}

function savePreferences() {
  if (initializing) return;
  clearTimeout(saveTimer);
  saveTimer = setTimeout(writePreferences, 120);
}

function writePreferences() {
  saveTimer = null;
  const { lang, displayTarget, soundMode, hideBody, position, customCoords,
    muteMode, muteUntil, appMutedUntil, customApps, blockedApps } = state;
  try {
    localStorage.setItem(PREF_KEY, JSON.stringify({
      ...appearanceValues(), lang, displayTarget, soundMode, hideBody, position, customCoords,
      muteMode, muteUntil, appMutedUntil, customApps, blockedApps: [...blockedApps],
      startup: document.getElementById('toggleStartup').getAttribute('aria-checked') === 'true'
    }));
    saveHint('saved');
  } catch {
    saveHint('unsaved');
  }
}

window.addEventListener('pagehide', () => {
  if (!saveTimer) return;
  clearTimeout(saveTimer);
  writePreferences();
});

function restorePreferences() {
  let p;
  try {
    p = JSON.parse(localStorage.getItem(PREF_KEY));
    const seenKey = PREF_KEY + '.introduced';
    if (!p && !localStorage.getItem(seenKey)) {
      localStorage.setItem(seenKey, '1');
      saveHint('autoSave');
      setTimeout(() => {
        if (!state.seq && !state.minimized && !document.hidden && !isSuppressed()) {
          spawnToast(t('liveBody'), t('liveApp'), 'wechat', false, 'preview', t('liveSender'));
        }
      }, 650);
    }
  } catch {
    saveHint('unsaved');
    return;
  }
  if (!p || typeof p !== 'object') return;
  state.lang = p.lang === 'en' ? 'en' : 'zh';
  state.hideBody = p.hideBody === true;
  document.getElementById('toggleHideBody').setAttribute('aria-checked', String(state.hideBody));
  document.getElementById('toggleStartup').setAttribute('aria-checked', String(p.startup !== false));
  if (Array.isArray(p.customApps)) {
    // Validate labels and IDs before using the existing app-row templates.
    state.customApps = p.customApps.filter(a => a && typeof a.id === 'string' &&
      /^[a-z0-9-]+$/.test(a.id) && [a.en, a.zh, a.proc].every(v =>
        typeof v === 'string' && v.length <= 84 && !/[<>"]/.test(v)))
      .map(({ id, en, zh, proc, enabled, hideBody }) =>
        ({ id, en, zh, proc, enabled: enabled === true, hideBody: hideBody === true }));
  }
  if (Array.isArray(p.blockedApps)) state.blockedApps = new Set(p.blockedApps.filter(k => typeof k === 'string'));
  state.appMutedUntil = Object.fromEntries(Object.entries(p.appMutedUntil || {})
    .filter(([, until]) => Number.isFinite(until) && until > Date.now()));
  if (p.muteMode === 'untilOff') state.muteMode = 'untilOff';
  if (['1h', 'today'].includes(p.muteMode) && Number.isFinite(p.muteUntil) && p.muteUntil > Date.now()) {
    state.muteMode = p.muteMode;
    state.muteUntil = p.muteUntil;
  }
  if (['br', 'tr', 'bl', 'tl', 'custom'].includes(p.position)) state.position = p.position;
  if (Number.isFinite(p.customCoords?.x) && Number.isFinite(p.customCoords?.y)) {
    state.customCoords = { x: p.customCoords.x, y: p.customCoords.y };
  }
  document.getElementById('posSelect').value = state.position;
  if (p.soundMode === 'off') setSoundMode('off', 1);
  if (p.displayTarget === 'cursor') setDisplayTarget('cursor', 1);
  applyAppearance(p);
}

restorePreferences();
applyResolvedTheme();
applyToastPosition();
setLanguage(state.lang, state.lang === 'zh' ? 0 : 1);
switchTab(0);
initializing = false;
schedulePauseExpiry();
