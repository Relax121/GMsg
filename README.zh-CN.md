<p align="center"><img src="docs/media/icon.png" width="104" alt="GMsg 图标"></p>
<h1 align="center">GMsg</h1>
<p align="center"><a href="README.md">English</a> · <a href="https://github.com/Relax121/GMsg/releases/latest">下载</a> · <a href="#安装">安装</a></p>

GMsg 面向长期用 Windows 笔记本内屏工作、没有外接显示器的人。读文档、改表格或写代码时，右下角的原生通知横幅可能盖住刚要读的几行内容。把通知全部关掉，又容易漏掉同事的回复或日程提醒。

GMsg 把通知压缩成可调宽度的短卡片。默认双行高 50 DIP，单行高 34 DIP，最多显示三张。瞥一眼能认出来源和正文，当前输入焦点也留在工作窗口。错过的消息仍可从 **Win+N** 回看。

![相同合成通知在 Windows 原生横幅与 GMsg 小卡片中的占位对比](docs/media/native-comparison.png)

这次对比里，Windows 原生横幅高 113 DIP，GMsg 默认卡片高 50 DIP。同样的合成消息在小屏右下角少挡约一半的垂直空间。原生横幅的高度会随内容、应用和系统设置变化。

![GMsg 最新版通知从屏幕边缘进入、堆叠并淡出](docs/media/live.gif)

## 哪些软件适用

| 来源 | 适用条件 |
| --- | --- |
| QQ、飞书、钉钉 | 在对应客户端开启 Windows 系统通知后，用一条新消息确认它出现在 **Win+N**。客户端的通知选项可能随版本变化。 |
| Chrome、Edge 网页通知 | 站点已获通知权限，浏览器把通知投递到 Windows 通知中心。 |
| 日历、邮件和其他 Windows 应用 | 提醒通过 Windows 系统通知发送，并可在 **Win+N** 查看。 |

已用 Windows PowerShell 和 Windows Terminal 的合成通知验证监听链路。应用自己绘制的私有浮窗，例如只在软件内部出现的聊天提醒，不会进入 GMsg。判断某款软件是否适用，最直接的方法是看新消息能否进 **Win+N**。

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

![GMsg 的不同宽度、密度和透明度](docs/media/sizes.png)

[宽版卡片在阅读界面上的效果](docs/media/large.png)

## 交互

- 拖动宽度、停留或不透明度滑块，屏幕对应位置会立即显示样张。松开后样张按所选时长淡出。
- 鼠标悬停会冻结倒计时，移出继续。右键立即关闭，左键在 300 毫秒保护期后尝试打开来源应用。
- 从托盘打开设置、发送样张、暂停真实通知或退出。关闭设置会销毁窗口和控件。
- 连接多块显示器时，首次到达的消息跟随当前前台窗口所在屏幕。本批通知使用该屏幕工作区，拖动设置面板到另一块屏幕后可在那块屏幕预览。

![Win32 设置面板和样张](docs/media/settings.png)

## 安装

### 接入真实通知

1. 在 Windows 11 x64 上双击 `GMsg-<版本>-x64-Setup.exe`。本地构建的安装器在 `dist` 目录。首次安装时确认 Windows 管理员提示，安装器会信任本版的本地签名证书并安装程序。 [GitHub Releases](https://github.com/Relax121/GMsg/releases)
2. 安装后打开 **GMsg**，点击 **通知访问**，在 Windows 提示中允许。从开始菜单也可以再次打开设置。
3. 关闭 Windows **请勿打扰**，再发一条新消息，同时检查 GMsg 卡片和 **Win+N**。只想显示 GMsg 卡片时，到 **设置 → 系统 → 通知 → 对应应用** 取消勾选 **显示通知横幅**，保留通知和 **在通知中心显示通知**。来源应用也需要开启自己的 Windows 系统通知选项。 [Windows 通知设置](https://support.microsoft.com/windows/notifications-and-do-not-disturb-in-windows-feeca47f-0baf-5680-16f0-8801db1a8466)

安装器只把本版签名者的公开证书加入本机 **受信任的人员** 存储区。测试签名用于本机安装，正式对外分发时应使用受信任发布者签名。 [微软 MSIX 签名说明](https://learn.microsoft.com/windows/msix/package/sign-msix-package-guide)

### 先试样张

双击 `gmsg.exe` 或解压便携预览 ZIP，再点击 **发送样张**。托盘图标可能收在任务栏的展开菜单中。 [GitHub Releases](https://github.com/Relax121/GMsg/releases)

更新时，下载并运行新版安装器。便携版退出后可替换 EXE。需要卸载时，在 **设置 → 应用 → 已安装的应用** 移除 GMsg。

## 性能实测

以下为 2026-12-02 在单台 Windows 11 x64（内部版本 26200）、Intel Core i7‑12700H、150% 缩放下实测的内部构建 `0.1.4` 基线。

| 安装版场景 | 样本 | 物理工作集 | 私有提交量 |
| --- | ---: | ---: | ---: |
| 后台静默，回收后稳定阶段 | 两段各取末尾 20 次，共 40 次 | 0.70–1.36 MiB | 7.95–8.34 MiB |
| 设置关闭，系统通知卡片刚出现 | 15 条 | 13.5–23.6 MiB | 12.7–14.0 MiB |
| 设置窗口打开，无卡片 | 8 次 | 32.7 MiB | 8.0 MiB |

**系统通知响应中位数 195 毫秒**。设置关闭时，用 Windows PowerShell 发送 5 轮、每轮 3 条合成通知，15 条均经 Windows 通知监听显示。计时从提交给 Windows 到 GMsg 卡片窗口报告可见，范围为 166–234 毫秒。测试未覆盖聊天网络送达或入场动画结束。详见 [测试方法和原始样本](docs/performance.md)。

## 隐私

应用用 Rust 和 `windows-rs` 直连 Win32、Direct2D、DirectWrite。静默时释放画布与窗口，并申请回收物理页。只有界面偏好写入注册表，消息内容仅在卡片或候补消息需要时留在内存里。

## Windows 接口边界

- 监听能力取决于 MSIX 身份、用户授予的权限，以及来源应用是否发送 Windows 系统通知。第三方程序自己的私有浮窗不进入这条通道。 [Microsoft 通知监听](https://learn.microsoft.com/en-us/windows/apps/develop/notifications/app-notifications/notification-listener)
- Windows 只向监听者公开通知来源和可读内容。左键打开来源应用，精准跳转可以在 **Win+N** 里点击原通知完成。
- 通知优先读取 Windows 登记的应用图标，必要时从应用的系统快捷入口提取。取不到图标时，卡片显示通用图标和应用名称。
- Windows 11「请勿打扰」生效时，GMsg 收起已显示的卡片，暂停新卡片和样张。关闭后只显示新收到的通知。勿扰期间的原通知仍可在 **Win+N** 回看。GMsg 只读取 Windows 当前的勿扰配置。若系统版本未提供可读取的勿扰状态，仍会检查专注会话、演示和全屏状态，也可从托盘手动暂停真实通知。 [Windows 请勿打扰](https://support.microsoft.com/windows/notifications-and-do-not-disturb-in-windows-feeca47f-0baf-5680-16f0-8801db1a8466)

## 开发与发布

安装 Rust MSVC 工具链、C++ Build Tools 与 Windows SDK。运行 `./scripts/check.ps1` 检查格式、编译和测试，运行 `./scripts/package.ps1` 生成签名测试包与安装器。发布版本取自 `Cargo.toml`，Windows MSIX 部署编号单独递增，便于覆盖本地测试构建。GMsg 演示媒体可用 `./scripts/readme-media.ps1` 重建，需要 Python 与 Pillow。

详细说明见 [产品决策](docs/product/README.md)、[架构](docs/architecture/README.md)、[验收步骤](docs/verification.md) 与 [贡献指南](CONTRIBUTING.md)。项目介绍与工程组织参考了 [ftop](https://github.com/Nongfsq/ftop)，Windows 源码和媒体为本项目创作。源码采用 [MIT 许可证](LICENSE)。
