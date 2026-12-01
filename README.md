<p align="center"><img src="docs/media/icon.png" width="104" alt="Glance Notify app icon"></p>
<h1 align="center">Glance Notify · 掠影</h1>
<p align="center">Compact desktop notifications for Windows 11.</p>
<p align="center"><a href="README.zh-CN.md">中文说明</a> · <a href="https://github.com/Relax121/glance-notify/releases/latest">Download</a> · <a href="#install">Install</a></p>

![Notification cards arriving, stacking and fading over a document](docs/media/live.gif)

Glance Notify turns Windows system notifications into small, temporary cards. The first line shows the source and sender, and the second gives the message the full card width. The compact single-line mode takes 34 device-independent pixels. Windows Notification Center remains your place to revisit messages.

## Layouts and placement

| Control | Options |
| --- | --- |
| Density | 50 DIP two-line cards or 34 DIP single-line capsules |
| Width | 200–480 DIP, starting at 312 |
| Position | Four corners or top center, inset 14 DIP from the working area |
| Duration | 2–8 seconds, starting at 4 |
| Background opacity | 40–100%, starting at 94% |
| Stack | Three visible cards, expanding away from the edge |

![Width, density and opacity examples](docs/media/sizes.png)

[Wide card on the staged reading desktop](docs/media/large.png)

## Interaction

- Hover to pause a card's timer. Move away to resume it.
- Left-click opens the source app when Windows can resolve its identity. The first 300 ms are protected. Right-click dismisses the card.
- Incoming cards slide in at the anchor. A burst fades out the oldest card and retains the latest arrival while space opens. Windows' animation preference disables sliding.
- Use the tray icon to open settings, send a sample, pause live notifications or quit. Change any slider to see the sample at the chosen screen edge. The settings window is destroyed on close.

![Glance Notify settings and live preview](docs/media/settings.png)

## Install

**Live notifications.** On Windows 11 x64, double-click `GlanceNotify-0.1.1-x64-Setup.exe` and approve the Windows administrator prompt for the first installation. The setup installs the signed package for your Windows account. Open **掠影 · Glance Notify** and select **通知访问** to grant Windows notification access. [Download setup](https://github.com/Relax121/glance-notify/releases/download/v0.1.1/GlanceNotify-0.1.1-x64-Setup.exe)

The test installer adds its public signing certificate to the machine's Trusted People store. Use a trusted publisher signing certificate for production distribution. [Microsoft's MSIX signing guide](https://learn.microsoft.com/windows/msix/package/sign-msix-package-guide)

**Preview.** Run `glance-notify.exe` or extract the preview ZIP, then select **发送样张** to display a sample. The tray can be in the taskbar overflow menu. [GitHub Releases](https://github.com/Relax121/glance-notify/releases)

For each source, open **Windows Settings → System → Notifications → app**, turn off its banners and keep it enabled in Notification Center. Enable system notifications in Feishu, DingTalk, QQ or your browser where the application offers that option. Only Windows system toasts delivered to the listener feed Glance Notify. [Windows notification settings](https://support.microsoft.com/windows/notifications-and-do-not-disturb-in-windows-feeca47f-0baf-5680-16f0-8801db1a8466)

To update the preview, quit and replace the EXE. To update the installed version, run the newer setup. Remove an installed package from **Settings → Apps → Installed apps**.

## Commands

```powershell
.\dist\glance-notify.exe --settings
.\dist\glance-notify.exe --demo
.\dist\glance-notify.exe --toggle
.\dist\glance-notify.exe --background
.\dist\glance-notify.exe --quit
```

Windows can selectively silence notifications for presentations and full-screen apps. Glance Notify checks that state, supported Windows Focus sessions and full-screen window bounds. The independent Do Not Disturb switch is covered only when Windows reports a corresponding quiet state. Use the tray's Pause option whenever you need guaranteed silence. [Focus session behavior](https://learn.microsoft.com/en-us/windows/apps/windows-app-sdk/applifecycle/focus-session)

## Resource use and privacy

Rust calls Win32, Direct2D and DirectWrite through `windows-rs`. The tray process waits on the message loop at rest. The card surfaces, Direct2D target and transient UI are dropped when their windows close. When the application goes idle it requests a physical working-set trim. Only the visual preferences are persisted as a registry value. Message content stays in memory while the card or pending arrival needs it.

The engineering targets are 3–5 MiB resident, 1–3 MiB after idle trimming and millisecond-scale presentation. See the [performance notes](docs/performance.md) for measurements, conditions and the benchmark script.

## Windows API limits

The notification listener exposes the notification source and visual content. It has no supported interface for suppressing another app's banner before presentation or replaying its private toast click arguments. Use **Win+N** to click the original toast when you need the exact conversation. Availability depends on Windows, each producer and its notification settings. [Microsoft notification listener documentation](https://learn.microsoft.com/en-us/windows/apps/develop/notifications/app-notifications/notification-listener)

## Develop

Install stable Rust for `x86_64-pc-windows-msvc`, MSVC C++ Build Tools and the Windows SDK. From the repository root:

```powershell
rustup component add rustfmt
.\scripts\check.ps1
.\scripts\package.ps1
```

The media uses samples drawn by the application. Rebuild it with `./scripts/readme-media.ps1` and Python with Pillow installed. See the [product notes](docs/product/README.md), [architecture](docs/architecture/README.md), [verification guide](docs/verification.md) and [contributing guide](CONTRIBUTING.md).

Glance Notify takes its repository presentation and lightweight design cues from [ftop](https://github.com/Nongfsq/ftop). The Windows implementation and artwork were created for this project. See [MIT license](LICENSE).
