<p align="center"><img src="docs/media/branding/icon.png" width="96" alt="GMsg 图标"></p>
<h1 align="center">GMsg</h1>
<p align="center"><strong>把 Windows 通知留在屏幕一角。</strong><br>适用于 Windows 11 x64 的轻量通知卡片。</p>
<p align="center"><a href="#下载和安装">下载和安装</a> · <a href="#卡片设置">卡片设置</a> · <a href="docs/releases/v0.2.12.md">0.2.12 更新记录</a> · <a href="LICENSE">MIT 许可</a></p>

![GMsg 0.2.12 默认右下角的通知卡片依次出现、堆叠和淡出](docs/media/v0.2.12/notification-stack.gif)

在笔记本内屏看文档、表格或代码时，GMsg 用一张短卡片显示消息来源、发件人和正文。卡片出现时，键盘焦点留在正在使用的窗口。错过的通知可以按 **Win + N** 回看。

## 下载和安装

当前说明对应 **GMsg 0.2.12**。已有这版安装包时，使用下表中的文件。已公开的版本可在 GitHub 查看。[GitHub Releases](https://github.com/Relax121/GMsg/releases)

| 文件 | 用途 |
| --- | --- |
| `GMsg-0.2.12-x64-Setup.exe` | Windows 11 x64 安装和覆盖升级 |
| `GMsg-0.2.12-x64-Setup.exe.sha256` | 用于核对安装器的 SHA-256 |
| `LICENSE.txt` | MIT 许可证 |

1. 双击安装器。首次安装本地测试签名包时，按 Windows 提示确认测试证书。升级时直接运行新版安装器。
2. 打开 GMsg 设置。如果看到「通知访问」，点击并在 Windows 提示中选择「允许」。连接成功后，设置显示「已连接 Windows 系统通知」，授权按钮会隐藏。
3. 点击「发送样张」体验卡片。要验证真实通知，关闭 Windows「请勿打扰」，让一个启用了系统通知的应用发送新消息，再用 **Win + N** 核对。

从 **Windows 设置 → 应用 → 已安装的应用** 可以卸载 GMsg。签名和校验方式见[打包说明](dist/README.md)。

## 能做什么

- **直接操作卡片。** 悬停会固定卡片并暂停倒计时，移开后继续。右键关闭卡片。左键点击真实通知时，GMsg 会尝试在 Windows 通知中心打开唯一匹配的原通知。找不到唯一匹配时，通知中心会保持打开。新卡片出现后的前 300 毫秒会忽略左键误触。
- **继续收消息。** 最多同时显示三张卡片。新消息绕过悬停的卡片，堆满时最早的非悬停卡片先淡出。GMsg 读取到 Windows「请勿打扰」开启时，会收起卡片并暂停弹出。
- **按应用保留系统通知。** 在 GMsg 点击「系统通知设置」，进入对应应用，关闭「显示通知横幅」，保留该应用的通知开关和「在通知中心显示通知」。QQ、飞书、钉钉需在客户端启用 Windows 系统通知。Chrome、Edge 的网站通知还需要网站权限。[Windows 通知设置](https://support.microsoft.com/windows/notifications-and-do-not-disturb-in-windows-feeca47f-0baf-5680-16f0-8801db1a8466)
- **从托盘管理。** 点击托盘图标打开设置。关闭设置窗口会保存偏好，GMsg 继续在托盘运行。安装版支持「开机自启」。「检查更新」会用默认浏览器打开 GitHub Releases。

同一条合成通知在左侧为实拍的 Windows 横幅，右侧为 GMsg 默认单行卡片。两者按同一比例展示，高度分别为 113 DIP 和 34 DIP。Windows 横幅高度会随应用、内容和系统设置变化。

![合成通知的同尺度对比，左侧为 Windows 原生横幅，右侧为 GMsg 默认单行卡片](docs/media/v0.2.12/native-comparison.png)

## 卡片设置

| 设置 | 默认 | 可选范围 |
| --- | --- | --- |
| 卡片宽度 | 276 DIP | 200–480 DIP |
| 排版 | 极简单行，34 DIP 高 | 极简单行或紧凑双行（50 DIP 高） |
| 停留时长 | 4.0 秒 | 2.0–8.0 秒，每格 0.1 秒 |
| 背景不透明度 | 94% | 40%–100%，只调卡片底色 |
| 位置 | 右下角 | 其余三角和顶部居中，距工作区边缘 14 DIP |

![GMsg 0.2.12 默认设置和右下角样张](docs/media/v0.2.12/settings-default.png)

### 调整宽度

拖动「卡片宽度」滑块，右下角样张实时改变宽度。演示从默认 276 DIP 拖到 420 DIP，再拖回 276 DIP。

![拖动宽度滑块，卡片从 276 DIP 变为 420 DIP 再回到默认宽度](docs/media/v0.2.12/adjust-width.gif)

### 调整高度

打开「排版」，从默认「极简单行」切换到「紧凑双行」。样张高度从 34 DIP 变为 50 DIP，宽度仍为 276 DIP。

![打开排版下拉菜单，选中紧凑双行后卡片高度从 34 DIP 变为 50 DIP](docs/media/v0.2.12/adjust-height.gif)

演示用 0.2.12 便携预览界面、原生渲染的合成通知和提供的桌面背景合成。各动图均从默认设置开始。

## 数据与性能

GMsg 使用 Rust、Win32、Direct2D 和 DirectWrite。通知内容仅在需要显示时留在内存，配置只保存显示偏好。卡片全部关闭后会回收绘图资源。点击「检查更新」由浏览器访问发布页。

内部构建 `0.1.4` 在一台 Windows 11 x64 电脑上测得 15 条系统合成通知的可见延迟中位数为 195 毫秒。[历史测量方法和原始数据](docs/performance.md)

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

目录与文档结构参考 [frun](https://github.com/Nongfsq/frun)。GMsg 使用 [MIT 许可](LICENSE)。
