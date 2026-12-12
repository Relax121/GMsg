<p align="center"><img src="docs/media/branding/icon.png" width="96" alt="GMsg 图标"></p>
<h1 align="center">GMsg</h1>
<p align="center"><strong>消息看一眼，手上的工作接着做。</strong><br>适用于 Windows 11 x64 的轻量通知卡片。</p>
<p align="center"><a href="https://github.com/Relax121/GMsg/releases/download/v0.3.0/GMsg-0.3.0-x64-Setup.exe"><strong>下载 GMsg 0.3.0（x64）</strong></a> · <a href="https://relax121.github.io/GMsg/design/v0.3.0/">在线交互体验</a> · <a href="#安装与授权">安装与授权</a> · <a href="docs/releases/v0.3.0.md">更新记录</a></p>

![GMsg 0.3.0 深色模式的双栏设置，左侧显示通用、外观、应用导航](docs/media/v0.3.0/settings-general.png)

## 为什么选择 GMsg

- **一个安装器。** 双击安装并在 Windows 中授权，GMsg 就能接收系统通知。程序独立运行，无需安装 Windhawk 或管理模块。
- **给小屏多留一点空间。** 默认单行卡片高 **34 DIP**，想多看一行可切到 **50 DIP** 的紧凑双行。通知贴边出现，键盘焦点留在正在使用的窗口。
- **后台常驻，按需绘制。** GMsg 使用 Rust、Win32、Direct2D 和 DirectWrite。关闭设置窗口会销毁其控件，最后一张卡片关闭后会释放绘图资源。历次实测含版本和测试条件。[性能记录](docs/performance.md)

## 安装与授权

1. 从 [v0.3.0 发布页](https://github.com/Relax121/GMsg/releases/tag/v0.3.0) 下载并运行 `GMsg-0.3.0-x64-Setup.exe`。安装器使用 GMsg 的本地签名证书，Windows 可能请求管理员权限确认信任。升级时运行新版安装器即可。[安装包校验与打包](dist/README.md)
2. 右键点击托盘图标，选择「通知设置」。在「通用 → Windows 通知」下点击「通知访问」，按 Windows 提示选择「允许」。成功后会显示「已连接 Windows 系统通知」。
3. 点击右下角「测试通知」预览。验证真实通知时，关闭 Windows「请勿打扰」，让已开启系统通知的应用发送一条新消息。想登录后自动运行，可开启「通用 → 开机自启」。

**只看 GMsg 卡片，同时保留 Win + N 记录。** 在「通用 → Windows 通知」点「打开设置」。选择对应应用，关闭「显示通知横幅」，保留总通知开关和「在通知中心显示通知」。飞书、钉钉、QQ 等客户端需启用自身的 Windows 系统通知。浏览器网站通知还需要相应站点权限。[Windows 通知设置](https://support.microsoft.com/windows/notifications-and-do-not-disturb-in-windows-feeca47f-0baf-5680-16f0-8801db1a8466)

## 使用通知卡片

- **快速扫一眼。** 卡片显示来源和可用正文。「外观」可设为同时显示 1–3 张。同一来源短时间内的多条通知可以合并显示。
- **停下来读。** 悬停会固定当前卡片并暂停倒计时，移开鼠标后继续。悬停时可点关闭按钮，也可右键关闭卡片。
- **回看近期通知。** 左键点击托盘图标，查看最近错过的最多八条 GMsg 提醒。列表和角标随进程退出清除。按 **Win + N** 可以查看 Windows 通知中心。
- **回到原通知。** 左键点击单条 Windows 通知卡片时，GMsg 会尝试打开通知中心中的唯一匹配项。合并卡片及找不到唯一匹配的通知会打开通知中心。卡片出现后的前 300 毫秒会忽略左键。
- **需要专注时。** Windows「请勿打扰」会暂停弹卡。也可从 GMsg 托盘右键菜单选择静音一小时、静音到本地午夜或手动恢复。全局隐藏正文位于「通用」，按来源的隐藏正文、静音及屏蔽在「应用」中设置。

### 微信消息提醒

「应用 → 微信消息提醒」默认关闭。开启后，GMsg 可读取受支持的电脑版微信通过 Windows 辅助功能提供的会话预览，也可在已授权的 Windows 通知中识别微信和「手机连接」转发的微信通知。

显示「等待会话列表」时，当前微信客户端尚未向 Windows 提供可读取的会话列表，桌面预览路径暂时无法出卡。能否收到提醒仍取决于微信客户端或「手机连接」是否提供相应来源。关闭开关会停止微信会话预览监听。

## 卡片设置

| 设置 | 默认 | 可选范围 |
| --- | --- | --- |
| 卡片宽度 | 276 DIP | 200–480 DIP |
| 排版 | 极简单行，34 DIP 高 | 极简单行或紧凑双行，后者高 50 DIP |
| 停留时长 | 4.0 秒 | 2.0–8.0 秒，每格 0.1 秒 |
| 背景不透明度 | 94% | 40%–100%，只调卡片底色 |
| 最多显示 | 3 张 | 在「外观」选择 1–3 张 |
| 位置 | 右下角 | 四个角或自定义，四角预设距工作区边缘 14 DIP |
| 主题 | 跟随系统 | 跟随系统、浅色、深色 |
| 通知显示器 | 显示器 1 | 指定显示器、主屏幕或跟随鼠标。指定屏幕断开时回退，重连后恢复 |
| 界面语言 | 简体中文 | 在「通用」切换简体中文或 English |

拖动外观滑块时可实时查看样张。选择「通用 → 位置 → 自定义…」后，移动鼠标预览、点击保存、按 Esc 取消。「应用」中的规则匹配通知来源 ID 或来源提供的可执行文件名，可用「使用最近来源」填入 GMsg 已识别的来源。

## 数据与卸载

GMsg 在本机内存中处理通知正文、近期列表和来源图标。Windows 负责保留通知中心里的记录。GMsg 保存卡片样式、语言、显示器、自定义位置、应用规则和微信开关等偏好，相关值位于当前用户的 `HKEY_CURRENT_USER\Software\GlanceNotify`，安装版的写入由 Windows 放在应用包的专用注册表中。通知授权和开机自启由 Windows 管理。点击侧栏「检查更新」会由默认浏览器打开 GitHub Releases。

可从 **Windows 设置 → 应用 → 已安装的应用** 卸载 GMsg。下载的安装器和同名校验文件在你选定的下载目录。首次确认的测试证书位于 **本地计算机 → 受信任的人 → 证书**。安装包标识为 `GlanceNotify.Desktop`。[Windows 的 MSIX 文件和注册表存储](https://learn.microsoft.com/windows/msix/desktop/desktop-to-uwp-behind-the-scenes)

## 开发

需要 Rust MSVC 工具链、C++ Build Tools 和 Windows SDK。在仓库根目录运行 `./scripts/check.ps1` 检查格式、编译和测试，运行 `./scripts/package.ps1 -ReleaseOnly` 构建安装包。

[开发文档](docs/README.md) · [架构](docs/architecture/README.md) · [Windows 验收](docs/verification.md) · [贡献指南](CONTRIBUTING.md) · [MIT 许可](LICENSE)
