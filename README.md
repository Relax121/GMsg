<p align="center"><img src="docs/media/branding/icon.png" width="96" alt="GMsg 图标"></p>
<h1 align="center">GMsg</h1>
<p align="center"><strong>把 Windows 通知留在屏幕一角。</strong><br>适用于 Windows 11 x64 的轻量通知卡片。</p>
<p align="center"><a href="#下载">下载</a> · <a href="#为什么选择-gmsg">为什么选择 GMsg</a> · <a href="#卡片设置">卡片设置</a> · <a href="#你的数据">你的数据</a> · <a href="docs/releases/v0.2.12.md">0.2.12 更新记录</a> · <a href="LICENSE">MIT 许可</a></p>

![GMsg 0.2.12 默认右下角的通知卡片依次出现、堆叠和淡出](docs/media/v0.2.12/notification-stack.gif)

在笔记本内屏看文档、表格或代码时，Windows 原生横幅容易遮挡正文，开「请勿打扰」又会漏掉消息。GMsg 用一张贴边短卡片实时显示消息来源、发件人和正文，在及时看到提醒的同时保留完整的阅读视野。卡片出现时，键盘焦点留在正在使用的窗口；错过的通知可以按 **Win + N** 回看。

## 为什么选择 GMsg

### 下载一个安装器，授权后就能收通知

双击 `GMsg-<版本>-x64-Setup.exe`，完成安装后允许 Windows 通知访问，就能开始接收系统通知。GMsg 是独立应用。Windhawk 的通知方案需要先安装 Windhawk，再选装对应模块。NotifyLite 的安装指南要求下载 ZIP、解压，再从解压目录运行 `Install.bat`。[下载 GMsg](#下载) · [Windhawk 模块目录](https://windhawk.net/mods) · [NotifyLite 安装指南](https://github.com/AfaqAhmad0/NotifyLite/blob/master/docs/installation.md)

### 小屏也能看清，卡片高度随手切换

TopNotify 和 Toaster 可以移动 Windows 原生横幅，横幅沿用系统的尺寸和排版。GMsg 用贴边短卡显示通知，默认是 **34 DIP 单行**，想多看一行时可切换为 **50 DIP 双行**。卡片依次淡入、堆叠和淡出，弹出时键盘焦点留在当前窗口。[TopNotify](https://github.com/SamsidParty/TopNotify) · [Toaster](https://github.com/JxBP/Toaster) · [卡片设置](#卡片设置)

下图用同一条合成通知做同尺度对比。Windows 横幅高 113 DIP，GMsg 默认卡片高 34 DIP，约少占 **70% 的垂直空间**。Windows 横幅高度会随应用、内容和系统设置变化。

![同一条合成通知的同尺度对比，左侧是 Windows 原生横幅，右侧是 GMsg 默认单行卡片](docs/media/v0.2.12/native-comparison.png)

### 后台常驻开销有同机实测

在这台电脑上，GMsg 空闲时的物理工作集约为 **8.8 MiB**，约是 Windhawk 加 Dynamic Island 后台配置的 **1/15**。

| 后台进程 | 物理工作集 | 私有提交 | 平均 CPU |
| --- | ---: | ---: | ---: |
| GMsg 本机安装版（MSIX 包版本 `0.1.19.0`，1 个进程） | **8.8 MiB** | **8.1 MiB** | **0.00%** |
| Windhawk `1.7.3` + Dynamic Island `1.4.0`（2 个进程） | 129.5–129.6 MiB | 72.9–73.1 MiB | 0.14%–0.39% |

2026 年 12 月 9 日在同一台 Windows 11 25H2、i7‑12700H（20 个逻辑处理器）的电脑上采样，两轮空闲测量约为 46 秒和 30 秒。内存取各轮中位数，CPU 按整机算力计算。两轮均未观测到 GMsg 的 CPU 时间增长。Windhawk 的管理界面进程单独计量。Dynamic Island 同时提供媒体、剪贴板等功能，表中记录的是这套后台配置的实际开销。[Dynamic Island 功能说明](https://windhawk.net/mods/dynamic-island-for-windows)

## 能做什么

### 消息来了，看一眼就好

卡片贴在屏幕边缘，最多同时显示三张。消息来源、发件人和正文都在上面，键盘焦点留在当前窗口。GMsg 读取到 Windows「请勿打扰」开启时，会收起卡片并暂停弹出。

![通知在编辑文档时依次堆叠，开启请勿打扰后收起](docs/media/v0.2.12/notifications-and-dnd.gif)

### 鼠标移上去，卡片就等你

悬停会固定卡片并暂停倒计时，移开后继续。新消息会绕开悬停的卡片，堆满时最早的非悬停卡片先淡出。右键可以立即关闭卡片。

![悬停固定一张通知，新通知绕开它，移开鼠标后恢复倒计时并右键关闭另一张卡片](docs/media/v0.2.12/hover-and-dismiss.gif)

### 点击卡片，回到原通知

左键点击真实通知，GMsg 会尝试在 Windows 通知中心打开唯一匹配的原通知。找不到唯一匹配时，通知中心会保持打开，供你选择。卡片出现后的前 300 毫秒会忽略左键误触。

![点击合成通知卡片以打开唯一匹配项，遇到重复通知时留在通知中心](docs/media/v0.2.12/open-original-notification.gif)

### 保留通知中心里的消息

在 GMsg 点击「系统通知设置」，进入对应应用，关闭「显示通知横幅」，保留该应用的通知开关和「在通知中心显示通知」。QQ、飞书、钉钉需要开启客户端的 Windows 系统通知。Chrome、Edge 的网站通知还需要网站权限。[Windows 通知设置](https://support.microsoft.com/windows/notifications-and-do-not-disturb-in-windows-feeca47f-0baf-5680-16f0-8801db1a8466)

![从 GMsg 打开系统通知设置，只关闭横幅并保留通知中心](docs/media/v0.2.12/keep-notification-center.gif)

### 设置关掉，GMsg 留在托盘

点击托盘图标打开设置，关闭窗口会保存偏好。安装版可以在设置里开启「开机自启」，点击「检查更新」会在浏览器打开 GitHub Releases。

![从托盘打开设置，开启自启，关闭设置后从托盘再次打开并检查更新](docs/media/v0.2.12/settings-and-tray.gif)

动图采用 GMsg 原生卡片、设置界面和合成通知。标有「流程示意」的画面用于说明 Windows 或浏览器中的操作。

## 卡片设置

| 设置 | 默认 | 可选范围 |
| --- | --- | --- |
| 卡片宽度 | 276 DIP | 200–480 DIP |
| 排版 | 极简单行，34 DIP 高 | 极简单行或紧凑双行（50 DIP 高） |
| 停留时长 | 4.0 秒 | 2.0–8.0 秒，每格 0.1 秒 |
| 背景不透明度 | 94% | 40%–100%，只调卡片底色 |
| 位置 | 右下角 | 四个角或自定义位置。四角预设距工作区边缘 14 DIP |

![GMsg 0.2.12 默认设置和右下角样张](docs/media/v0.2.12/settings-default.png)

### 调整宽度

拖动「卡片宽度」滑块，右下角样张实时改变宽度。演示从默认 276 DIP 拖到 420 DIP，再拖回 276 DIP。

![拖动宽度滑块，卡片从 276 DIP 变为 420 DIP 再回到默认宽度](docs/media/v0.2.12/adjust-width.gif)

### 调整高度

打开「排版」，从默认「极简单行」切换到「紧凑双行」。样张高度从 34 DIP 变为 50 DIP，宽度仍为 276 DIP。

![打开排版下拉菜单，选中紧凑双行后卡片高度从 34 DIP 变为 50 DIP](docs/media/v0.2.12/adjust-height.gif)

演示用 0.2.12 便携预览界面、原生渲染的合成通知和提供的桌面背景合成。各动图均从默认设置开始。

## 性能

GMsg 使用 Rust、Win32、Direct2D 和 DirectWrite，卡片全部关闭后会回收绘图资源。

内部构建 `0.1.4` 在一台 Windows 11 x64 电脑上测得 15 条系统合成通知的可见延迟中位数为 195 毫秒。[历史测量方法和原始数据](docs/performance.md)

## 下载

GMsg 需要 Windows 11 x64。已发布的安装包在 [GitHub Releases](https://github.com/Relax121/GMsg/releases) 查看，选择要安装的版本，下载其中的 `GMsg-<版本>-x64-Setup.exe`。本说明对应 0.2.12，本地升级包位于 `dist/local-upgrade/0.2.12/`，包含安装器、同名 `.sha256` 校验文件和 `LICENSE.txt`。

双击安装器，按 Windows 提示完成安装。首次使用本地测试签名包时，需要确认测试证书。升级时运行新版安装器。安装后打开 GMsg，若看到「通知访问」，点击并在 Windows 提示中选择「允许」。连接成功后，设置会显示「已连接 Windows 系统通知」。

点击「发送样张」看看效果。要验证真实通知，先关闭 Windows「请勿打扰」，让一个启用了系统通知的应用发送新消息，再按 **Win + N** 核对。想开机就运行，在 GMsg 设置里打开「开机自启」。

想自己构建，准备 Rust MSVC 工具链、C++ Build Tools 和 Windows SDK，在仓库根目录运行 `./scripts/package.ps1`。安装包校验和打包方式见[打包说明](dist/README.md)。

不想用了，在 **Windows 设置 → 应用 → 已安装的应用** 中卸载 GMsg。下载文件和本地测试证书的位置见下面的「你的数据」。

## 你的数据

| 内容 | 存储位置 |
| --- | --- |
| 下载文件和便携版 | 安装器、`.exe.sha256`、`LICENSE.txt` 放在你选择的下载或解压目录。便携预览的 `gmsg.exe` 从解压目录运行。 |
| 安装版程序和图标 | 由 Windows 管理，默认在 `C:\Program Files\WindowsApps\<包全名>\`。程序是 `gmsg.exe`，包内图标放在 `Assets\`。 |
| 卡片设置 | 保存在当前用户注册表 `HKEY_CURRENT_USER\Software\GlanceNotify` 的 `Preferences` 值（`REG_DWORD`），包含宽度、停留时长、底色不透明度、排版和位置。安装版的写入由 Windows 存在该用户的 MSIX 专用注册表中，便携版直接写入当前用户注册表。 |
| 通知和来源图标 | GMsg 在内存中处理消息和图标。原始通知由 Windows 管理，可通过 **Win + N** 查看。GMsg 无消息日志、磁盘图标缓存或独立的 AppData 配置文件。 |
| 通知授权和开机自启 | 由 Windows 按用户和应用包管理。分别可在 **设置 → 隐私和安全性 → 通知** 与 **设置 → 应用 → 启动** 查看。 |
| 安装临时文件 | 安装器将内置的 MSIX 写入系统临时目录（通常为 `%TEMP%`），文件名为 `gmsg-install-<进程号>-<计时值>.msix`。安装器正常退出时会清理该文件。 |
| 本地测试证书 | 首次信任本地测试签名时，安装器将证书导入 **本地计算机 → 受信任的人 → 证书**（`Cert:\LocalMachine\TrustedPeople`）。 |

安装版的实际目录可在 PowerShell 中用 `Get-AppxPackage -Name GlanceNotify.Desktop | Select-Object -ExpandProperty InstallLocation` 查询。Windows 卸载 MSIX 时会清理应用包和包专用设置。下载文件、便携版写入的设置和本地测试证书仍可在上表对应的位置找到。若要重置便携版设置，从托盘退出 GMsg 后，在注册表编辑器中删除上述 `Preferences` 值即可。[Windows 的 MSIX 文件和注册表存储](https://learn.microsoft.com/windows/msix/desktop/desktop-to-uwp-behind-the-scenes)

GMsg 在本机处理通知。点击「检查更新」会由默认浏览器打开 GitHub 发布页。

## 文件与开发

| 路径 | 包含内容 |
| --- | --- |
| `src/core.rs` | 与 Windows API 无关的设置值、卡片位置、堆叠与计时 |
| `src/native/`、`src/setup.rs` | Windows 通知监听和权限、卡片绘制、设置、自启与安装器入口 |
| `packaging/` | MSIX 清单及 Windows 安装资源 |
| `scripts/`、`.github/` | 本地检查、打包、冒烟测试、媒体导出与持续集成 |
| [`docs/`](docs/README.md) | 产品、架构、验收、性能和版本更新说明 |
| [`docs/media/`](docs/media/README.md) | 公用图标、按版本归档的截图和动图，以及各版本的演示源素材 |
| [`dist/`](dist/README.md) | 安装文件说明及本地生成的包、校验值和许可证 |

开发需要 Rust MSVC 工具链、C++ Build Tools 和 Windows SDK。运行 `./scripts/check.ps1` 验证，运行 `./scripts/package.ps1` 构建测试包。[贡献指南](CONTRIBUTING.md)

## 许可

GMsg 使用 [MIT 许可](LICENSE)。文档结构参考 [frun](https://github.com/Nongfsq/frun)。
