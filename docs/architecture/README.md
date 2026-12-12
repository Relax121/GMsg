# 原生架构

| 层 | 责任 |
| --- | --- |
| `src/core.rs` | 纯 Rust。尺寸、坐标、DPI 换算、配置编码、卡片计时及交互阈值 |
| `src/native/listener.rs` | WinRT 访问授权、新增通知快照、来源应用激活 |
| `src/native/icon.rs` | 读取来源图标和生成填充更充分的托盘图标 |
| `src/native/render.rs` | 直接绘制直写文字和边框到 BGRA DIB，交由 Win32 layered window 合成 |
| `src/native/mod.rs` | 控制窗消息循环、托盘、最高三条卡片的生命周期、工作区、空闲资源释放 |
| `src/native/settings.rs` | 保留原生输入与键盘焦点，按需缓存页面，关闭设置时释放控件与绘制资源 |
| `src/native/settings/scene.rs` · `src/native/render/frame.rs` | 由设置窗口统一绘制，Direct2D 与 DirectWrite 按需更新区域，在首帧提交后启动切页计时 |
| `src/native/startup.rs` | 读取并切换 MSIX 登录自启动任务，识别 Windows 登录启动 |

监听器在收到新增事件时检查访问权限并将消息快照放入最多三条的内存队列，再唤醒控制窗。控制窗在静默与暂停时丢弃待显示快照。三槽数组保存可见卡片，一条新消息可以等待最旧卡淡出。真实通知和样张都调用同一 `Canvas::paint`。

控制窗用单个 Win32 定时器安排最近到期的时间。系统通知被来源应用替换或移除时，已显示的卡片按自己的计时退出。淡入和淡出阶段临时缩短到帧间隔，停留时直接等待到期。悬停暂停时不需要刷新。卡片内容写入可回收的内存 DIB，动画阶段复用已有像素。图标按需由单个后台任务读取，同一来源的可见卡片共享像素。最后一张卡片销毁后释放渲染器与位图并请求工作集修剪。

Per-Monitor V2 在创建任何窗口前启用。主显示器使用 `SPI_GETWORKAREA`，副屏使用 `GetMonitorInfoW` 的工作区。应用进一步为自动隐藏的任务栏预留空间。所有卡片使用 `WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW`。

MSIX 身份提供通知读取授权和 Windows 管理的登录自启动任务。自启动默认关闭，由安装版设置按钮启用。卡片样式保存在 `Preferences`（DWORD），时长小数位兼容原整数秒。语言和通知显示器分别写入 DWORD，自定义位置相对所选显示器工作区的偏移写入 `CustomPositionOffset`（QWORD）。滑块预览合并短时间内的变化，尺寸一致时复用卡片位图。用户点击「检查更新」后，默认浏览器打开 GitHub Releases。应用无消息日志。
