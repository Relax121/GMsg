<p align="center"><img src="docs/media/icon.png" width="104" alt="GMsg 图标"></p>
<h1 align="center">GMsg</h1>
<p align="center"><b>把通知留在屏幕一角。</b><br>为长期使用 Windows 笔记本内屏的人做的小卡片通知。</p>
<p align="center"><a href="README.md">English</a> · <a href="#下载">下载</a> · <a href="#用法">用法</a> · <a href="#性能">性能</a> · <a href="LICENSE">MIT 许可</a></p>

![GMsg 通知进入、堆叠并淡出](docs/media/live.gif)

小屏幕上，Windows 横幅容易盖住正在读的文档、表格单元格或代码。GMsg 把来源、发件人和正文装进短卡片，让你看一眼消息就能继续工作。卡片出现时，键盘焦点留在原来打开的窗口。错过内容可按 **Win + N** 回看。

![相同测试消息在 Windows 原生横幅和 GMsg 中的对比](docs/media/native-comparison.png)

图中实拍的 Windows 横幅高 113 DIP，GMsg 双行卡片高 50 DIP。首次使用采用 34 DIP 的极简单行。原生横幅大小随应用、内容和系统设置变化。

## 下载

| 文件 | 用途 |
| --- | --- |
| `GMsg-<版本>-x64-Setup.exe` | Windows 11 x64 一键安装器，支持真实通知 |
| `GMsg-<版本>-x64-Setup.exe.sha256` | 安装器校验值 |
| `LICENSE.txt` | MIT 许可证 |

从 [GitHub Releases](https://github.com/Relax121/GMsg/releases/latest) 下载。首次安装按 Windows 提示确认测试证书。打开 GMsg 后，若出现「通知访问」按钮，点击并在 Windows 提示中选择「允许」。连接系统通知后，按钮会隐藏。升级时运行新版安装器。卸载入口在 **设置 → 应用 → 已安装的应用**。测试签名相关说明见 [打包目录](dist/README.md)。

## 用法

1. 在 Windows「请勿打扰」关闭时，让 QQ、飞书或钉钉收到一条新消息。先确认消息出现在 **Win + N**，再看 GMsg 卡片。
2. 只想显示 GMsg 卡片时，点击「系统通知设置」，再进入对应应用。取消勾选「显示通知横幅」，保留该应用的通知总开关和「在通知中心显示通知」。[Windows 通知设置](https://support.microsoft.com/windows/notifications-and-do-not-disturb-in-windows-feeca47f-0baf-5680-16f0-8801db1a8466)
3. 从托盘打开设置。拖动滑块会更新屏幕角落的通知，角落空闲时会弹出样张。在浅色窗口或带纹理的桌布上更容易看出底色变化。右上角 × 会保存设置并关闭窗口，GMsg 留在托盘。安装版可以开启「开机自启」。点击「检查更新」会在默认浏览器打开 GMsg 的 GitHub 发布页，使用浏览器的登录状态查看。

| 操作 | 效果 |
| --- | --- |
| 鼠标移入卡片 | 固定当前卡片并暂停倒计时，移出后继续 |
| 左键点击真实通知 | 在 Windows 通知中心唯一匹配时打开对应原通知，否则停在通知中心。卡片出现后的 300 毫秒内忽略误触 |
| 右键点击卡片 | 立即关闭当前卡片 |
| 打开 Windows「请勿打扰」 | 系统状态可读取时，收起卡片并暂停新卡片和样张 |
| 按 **Win + N** | 查看保留在通知中心的原通知 |

![GMsg 通知设置与样张](docs/media/settings.png)

### 哪些应用适用

QQ、飞书、钉钉须开启各自的 Windows 系统通知。Chrome 和 Edge 的网站通知须取得网站权限并送入 Windows 通知中心。日历、邮件和其他程序用同样的方法判断。客户端自己画的提醒窗口不会被系统监听器接收。Windows 监听链路已用 PowerShell 和 Windows Terminal 的合成消息验证。[微软通知监听](https://learn.microsoft.com/windows/apps/develop/notifications/app-notifications/notification-listener)

### 卡片规格

| 设置 | 范围 |
| --- | --- |
| 排版 | 34 DIP 极简单行（默认）或 50 DIP 紧凑双行 |
| 宽度 | 200–480 DIP，默认 276 |
| 停留 | 2.0–8.0 秒，每格 0.1 秒 |
| 背景不透明度 | 40%–100%，仅调卡片底色 |
| 位置 | 右下角（默认），支持其余三角和顶部居中，距离工作区边缘 14 DIP |
| 堆叠 | 最多三张。新消息避开悬停卡片，堆满时最旧的非悬停卡片先淡出 |

![GMsg 的宽度、密度和透明度样例](docs/media/sizes.png)

[宽卡片效果](docs/media/large.png)

## 性能

2026-12-02 在单台 Windows 11 x64（26200）、Intel Core i7‑12700H、150% 缩放下测量内部构建 `0.1.4`。

| 安装版场景 | 样本 | 物理工作集 | 私有提交量 |
| --- | ---: | ---: | ---: |
| 后台静默，回收后稳定阶段 | 40 次 | 0.70–1.36 MiB | 7.95–8.34 MiB |
| 设置关闭，系统通知刚出现 | 15 条 | 13.5–23.6 MiB | 12.7–14.0 MiB |
| 设置打开，无卡片 | 8 次 | 32.7 MiB | 8.0 MiB |

窗口可见的中位时间为 **195 毫秒**。设置关闭时，5 轮共 15 条合成消息通过真实 Windows 通知通道，从提交给系统计时到卡片窗口报告可见。样本范围为 166–234 毫秒，聊天网络送达及入场动画的完成时间未纳入统计。[方法与原始样本](docs/performance.md)

GMsg 通过 Rust 调用 Win32、Direct2D 和 DirectWrite。消息正文只在内存里保留。应用保存界面偏好，静默时释放绘图资源。点击「检查更新」时由浏览器访问 GitHub，应用运行时没有定时联网。

## 文件与开发

| 目录 | 内容 |
| --- | --- |
| `src/` | 配置和卡片生命周期、Windows 通知监听、渲染、设置、自启动和安装器 |
| `packaging/` | MSIX 清单和 Windows 安装图标 |
| `scripts/` | 检查、打包、冒烟测试和媒体导出 |
| [`docs/`](docs/README.md) | 架构、性能、验收、发布记录和展示资源 |
| [`dist/`](dist/README.md) | 安装文件说明与校验入口 |

开发需要 Rust MSVC 工具链、C++ Build Tools 和 Windows SDK。运行 `./scripts/check.ps1` 检查，运行 `./scripts/package.ps1` 构建测试安装包。[贡献指南](CONTRIBUTING.md)

文档结构参考 [frun](https://github.com/Nongfsq/frun/blob/main/README.zh-CN.md)，项目展示参考 [ftop](https://github.com/Nongfsq/ftop)。GMsg 采用 [MIT 许可](LICENSE)。
