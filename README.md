<p align="center"><img src="docs/media/branding/icon.png" width="96" alt="GMsg 图标"></p>
<h1 align="center">GMsg</h1>
<p align="center"><strong>消息看一眼，手上的工作接着做。</strong><br>适用于 Windows 11 x64 的轻量通知卡片。</p>
<p align="center"><a href="https://github.com/Relax121/GMsg/releases/download/v0.2.14/GMsg-0.2.14-x64-Setup.exe"><strong>下载 GMsg 0.2.14（x64）</strong></a> · <a href="#安装与授权">安装与授权</a> · <a href="docs/releases/v0.2.14.md">更新记录</a></p>

![GMsg 0.2.14 在屏幕右下角依次显示、堆叠和淡出三张合成通知](docs/media/v0.2.14/notification-stack.gif)

## 为什么选择 GMsg

- **一个安装器。** 双击安装并在 Windows 中授权，GMsg 就能接收系统通知。程序独立运行，无需安装 Windhawk 或管理模块。
- **给小屏多留一点空间。** 默认单行卡片高 **34 DIP**，想多看一行可切到 **50 DIP** 的紧凑双行。通知贴边出现，键盘焦点留在正在使用的窗口。
- **后台常驻，按需绘制。** GMsg 使用 Rust、Win32、Direct2D 和 DirectWrite。关闭设置窗口会销毁其控件，最后一张卡片关闭后会释放绘图资源。历次实测含版本和测试条件。[性能记录](docs/performance.md)

## 安装与授权

1. 从 [v0.2.14 发布页](https://github.com/Relax121/GMsg/releases/tag/v0.2.14) 下载并运行 `GMsg-0.2.14-x64-Setup.exe`。首次安装可能会请求管理员权限，以信任这个安装包使用的 GMsg 本地测试证书。升级时运行新版安装器即可。[安装包校验与打包](dist/README.md)
2. 从托盘打开「通知设置」，在「通用 → Windows 通知」下点击「通知访问」，按 Windows 提示选择「允许」。成功后会显示「已连接 Windows 系统通知」。
3. 点击右上角「样张测试」预览。验证真实通知时，关闭 Windows「请勿打扰」，让已开启系统通知的应用发送一条新消息。想登录后自动运行，可开启「通用 → 开机自启」。

**只看 GMsg 卡片，同时保留 Win + N 记录。** 在「通用 → Windows 通知」点「打开设置」。选择对应应用，关闭「显示通知横幅」，保留总通知开关和「在通知中心显示通知」。飞书、钉钉、QQ 等客户端需启用自身的 Windows 系统通知。浏览器网站通知还需要相应站点权限。[Windows 通知设置](https://support.microsoft.com/windows/notifications-and-do-not-disturb-in-windows-feeca47f-0baf-5680-16f0-8801db1a8466)

## 使用通知卡片

- **快速扫一眼。** 卡片显示通知来源、标题和可用正文，最多同时显示三张。错过的 Windows 通知可以按 **Win + N** 回看。
- **停下来读。** 悬停会固定当前卡片并暂停倒计时，新消息绕开它堆叠。移开鼠标后继续倒计时，右键可立即关闭卡片。
- **回到原通知。** 左键点击 Windows 通知卡片时，GMsg 会在通知中心尝试打开唯一匹配项。找不到唯一匹配时，由你在通知中心选择。卡片刚出现的 300 毫秒内会忽略左键，避免误触。
- **需要专注时。** Windows「请勿打扰」会暂停弹卡，也可在 GMsg 托盘菜单中主动暂停。

### 微信消息提醒

「GMsg 专属 → 微信消息提醒」默认关闭。开启后，GMsg 可读取受支持的电脑版微信通过 Windows 辅助功能提供的会话预览，也可在已授权的 Windows 通知中识别微信和「手机连接」转发的微信通知。

显示「等待会话列表」时，当前微信客户端尚未向 Windows 提供可读取的会话列表，桌面预览路径暂时无法出卡。能否收到提醒仍取决于微信客户端或「手机连接」是否提供相应来源。关闭开关会停止微信会话预览监听。

## 卡片设置

![GMsg 0.2.14 深色模式的外观页，显示宽度、底色不透明度、停留时长、主题、排版与位置](docs/media/v0.2.14/settings-appearance.png)

| 设置 | 默认 | 可选范围 |
| --- | --- | --- |
| 卡片宽度 | 276 DIP | 200–480 DIP |
| 排版 | 极简单行，34 DIP 高 | 极简单行或紧凑双行，后者高 50 DIP |
| 停留时长 | 4.0 秒 | 2.0–8.0 秒，每格 0.1 秒 |
| 背景不透明度 | 94% | 40%–100%，只调卡片底色 |
| 位置 | 右下角 | 四个角或自定义，四角预设距工作区边缘 14 DIP |
| 主题 | 跟随系统 | 跟随系统、浅色、深色 |
| 通知显示器 | 显示器 1 | 在「通用」选择；显示器断开时回退，重连后恢复 |
| 界面语言 | 简体中文 | 在「通用」切换简体中文或 English |

拖动外观滑块时可实时查看样张。选择「外观 → 位置 → 自定义…」后，移动鼠标预览、点击保存、按 Esc 取消。0.2.14 的三页切换会整页替换内容，选中高亮按网页预览相同的 150 毫秒缓动滑动。

## 数据与卸载

GMsg 在本机内存中处理通知正文和来源图标。Windows 负责保留通知中心里的记录。GMsg 保存卡片样式、语言、显示器、自定义位置和微信开关等偏好，相关值位于当前用户的 `HKEY_CURRENT_USER\Software\GlanceNotify`，安装版的写入由 Windows 放在应用包的专用注册表中。通知授权和开机自启由 Windows 管理。点击「检查更新」会由默认浏览器打开 GitHub Releases。

可从 **Windows 设置 → 应用 → 已安装的应用** 卸载 GMsg。下载的安装器和同名校验文件在你选定的下载目录。首次确认的测试证书位于 **本地计算机 → 受信任的人 → 证书**。安装包标识为 `GlanceNotify.Desktop`。[Windows 的 MSIX 文件和注册表存储](https://learn.microsoft.com/windows/msix/desktop/desktop-to-uwp-behind-the-scenes)

## 开发

需要 Rust MSVC 工具链、C++ Build Tools 和 Windows SDK。在仓库根目录运行 `./scripts/check.ps1` 检查格式、编译和测试，运行 `./scripts/package.ps1 -ReleaseOnly` 构建安装包。

[开发文档](docs/README.md) · [架构](docs/architecture/README.md) · [Windows 验收](docs/verification.md) · [贡献指南](CONTRIBUTING.md) · [MIT 许可](LICENSE)
