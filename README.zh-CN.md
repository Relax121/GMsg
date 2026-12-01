<p align="center"><img src="docs/media/icon.png" width="104" alt="掠影图标"></p>
<h1 align="center">掠影 · Glance Notify</h1>
<p align="center">给 Windows 11 的小型桌面通知。</p>
<p align="center"><a href="README.md">English</a> · <a href="https://github.com/Relax121/glance-notify/releases/latest">下载</a> · <a href="#安装">安装</a></p>

![通知从屏幕边缘进入，堆叠后淡出](docs/media/live.gif)

掠影用小卡片显示飞书、钉钉、QQ、浏览器和系统日历等应用发到 Windows 的通知。读代码、文献或表格时，扫一眼就能看到通知来源和正文。错过的消息可以从 **Win+N** 打开的 Windows 通知中心回看。

## 排版与占位

| 项目 | 可选范围 |
| --- | --- |
| 紧凑双行 | 50 DIP，上行显示来源与发送者，下行全宽显示正文 |
| 极简单行 | 34 DIP，胶囊样式，名称和正文同行 |
| 卡片宽度 | 200–480 DIP，默认 312 DIP |
| 停留时长 | 2–8 秒，默认 4 秒 |
| 背景不透明度 | 40%–100%，默认 94%，保留 1 物理像素边框 |
| 位置 | 右下、左下、右上、左上、顶部居中，距工作区 14 DIP |
| 堆叠 | 最多三条，底部向上、顶部向下，刷屏时最旧一条提前淡出 |

![掠影的不同宽度、密度和透明度](docs/media/sizes.png)

[宽版卡片在阅读界面上的效果](docs/media/large.png)

## 交互

- 拖动宽度、停留或不透明度滑块，屏幕对应位置会立即显示样张。松开后样张按所选时长淡出。
- 鼠标悬停会冻结倒计时，移出继续。右键立即关闭，左键在 300 毫秒保护期后尝试打开来源应用。
- 从托盘打开设置、发送样张、暂停真实通知或退出。关闭设置会销毁窗口和控件。
- 连接多块显示器时，首次到达的消息跟随当前前台窗口所在屏幕。本批通知使用该屏幕工作区，拖动设置面板到另一块屏幕后可在那块屏幕预览。

![Win32 设置面板和样张](docs/media/settings.png)

## 安装

### 接入真实通知

1. 在 Windows 11 x64 上下载并双击 **`GlanceNotify-0.1.1-x64-Setup.exe`**。本地构建的安装器在 `dist` 目录。首次安装时确认 Windows 管理员提示，安装器会信任本版的本地签名证书并安装程序。 [直接下载安装器](https://github.com/Relax121/glance-notify/releases/download/v0.1.1/GlanceNotify-0.1.1-x64-Setup.exe)
2. 安装后打开 **掠影 · Glance Notify**，点击 **通知访问**，在 Windows 提示中允许。从开始菜单也可以再次打开设置。
3. 先发一条新消息，同时检查掠影卡片和 **Win+N**。验证成功后，到 **设置 → 系统 → 通知 → 对应应用** 关闭 **显示通知横幅**，保留通知和 **在通知中心显示通知**。来源应用也需要开启自己的 Windows 系统通知选项。 [Windows 通知设置](https://support.microsoft.com/windows/notifications-and-do-not-disturb-in-windows-feeca47f-0baf-5680-16f0-8801db1a8466)

安装器只把本版签名者的公开证书加入本机 **受信任的人员** 存储区。测试签名用于本机安装，正式对外分发时应使用受信任发布者签名。 [微软 MSIX 签名说明](https://learn.microsoft.com/windows/msix/package/sign-msix-package-guide)

### 先试样张

双击 `glance-notify.exe` 或解压便携预览 ZIP，再点击 **发送样张**。托盘图标可能收在任务栏的展开菜单中。 [GitHub Releases](https://github.com/Relax121/glance-notify/releases)

更新时，下载并运行新版安装器。便携版退出后可替换 EXE。需要卸载时，在 **设置 → 应用 → 已安装的应用** 移除掠影。

## 资源与隐私

应用用 Rust 和 `windows-rs` 直连 Win32、Direct2D、DirectWrite，无定时扫描。静默时释放画布与窗口，调用 `EmptyWorkingSet` 请求回收物理页。只有界面偏好写入注册表，消息内容仅在卡片或候补消息需要时留在内存里。性能目标为 3–5 MiB 常驻、空闲修剪后 1–3 MiB。实测条件和复测脚本见 [性能记录](docs/performance.md)。

## Windows 接口边界

- 监听能力取决于 MSIX 身份、用户授予的权限，以及来源应用是否发送 Windows 系统通知。第三方程序自己的私有浮窗不进入这条通道。 [Microsoft 通知监听](https://learn.microsoft.com/en-us/windows/apps/develop/notifications/app-notifications/notification-listener)
- Windows 只向监听者公开通知来源和可读内容。左键打开来源应用，精准跳转可以在 **Win+N** 里点击原通知完成。
- 通知优先使用 Windows 缓存的应用图标。缓存无对应图标时，卡片显示通用消息图标和应用名称。
- 掠影会检查全屏窗口、Windows 报告的演示与静默状态，以及受支持版本上的专注会话。独立开启的 Windows 11「勿扰」开关与专注会话是不同的状态，能否感知取决于系统是否报告对应的静默状态。需要确定不弹出时，可用托盘菜单暂停。 [Windows 专注会话](https://learn.microsoft.com/en-us/windows/apps/windows-app-sdk/applifecycle/focus-session)

## 开发与发布

安装 Rust MSVC 工具链、C++ Build Tools 与 Windows SDK。运行 `./scripts/check.ps1` 检查格式、编译和测试，运行 `./scripts/package.ps1` 生成签名测试包与安装器。演示媒体可用 `./scripts/readme-media.ps1` 重建，需要 Python 与 Pillow。

详细说明见 [产品决策](docs/product/README.md)、[架构](docs/architecture/README.md)、[验收步骤](docs/verification.md) 与 [贡献指南](CONTRIBUTING.md)。项目介绍与工程组织参考了 [ftop](https://github.com/Nongfsq/ftop)，Windows 源码和媒体为本项目创作。源码采用 [MIT 许可证](LICENSE)。
