<p align="center"><img src="docs/media/icon.png" width="104" alt="GMsg app icon"></p>
<h1 align="center">GMsg</h1>
<p align="center"><a href="README.zh-CN.md">中文说明</a> · <a href="https://github.com/Relax121/GMsg/releases/latest">Download</a> · <a href="#install">Install</a></p>

GMsg is for people who spend their workday on a small Windows laptop screen without an external monitor. A notification banner can cover a few lines of a document, cells in a spreadsheet, or the code you are about to edit. Turning off notifications altogether can mean missing an important reply or reminder.

GMsg fits the sender and message into a short card with adjustable width. The default card is 50 DIP tall and the single-line option is 34 DIP. Up to three cards can be visible while the active app keeps keyboard focus. Use **Win+N** to review messages in Windows Notification Center.

![The same synthetic message shown as a Windows banner and a GMsg card over a document](docs/media/native-comparison.png)

In this example, the Windows banner is 113 DIP tall and the default GMsg card is 50 DIP tall. The same message covers about half as much vertical space in the corner. Native banner height varies with the content, source app and system settings.

![Current GMsg cards arriving, stacking and fading](docs/media/live.gif)

## Which apps work

| Source | When GMsg can display it |
| --- | --- |
| QQ, Feishu and DingTalk | The client sends a Windows notification. Enable its system notification option where available and confirm a new message appears under **Win+N**. |
| Chrome and Edge website notifications | The site has notification permission and the browser delivers its notification to Windows Notification Center. |
| Calendar, mail and other Windows apps | The reminder appears in Windows Notification Center. |

The notification path was tested with synthetic Windows PowerShell and Windows Terminal notifications. Pop-ups drawn inside an app's own interface stay outside that path. Availability varies by app version and settings.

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

![GMsg settings and live preview](docs/media/settings.png)

## Install

**Live notifications.** On Windows 11 x64, double-click the `GMsg-<version>-x64-Setup.exe` installer and approve the Windows administrator prompt for the first installation. The setup installs the signed package for your Windows account. Open **GMsg** and select **通知访问** to grant Windows notification access. The packaging script puts locally built installers in `dist`. [GitHub Releases](https://github.com/Relax121/GMsg/releases)

The test installer adds its public signing certificate to the machine's Trusted People store. Use a trusted publisher signing certificate for production distribution. [Microsoft's MSIX signing guide](https://learn.microsoft.com/windows/msix/package/sign-msix-package-guide)

**Preview.** Run `gmsg.exe` or extract the preview ZIP, then select **发送样张** to display a sample. The tray can be in the taskbar overflow menu. [GitHub Releases](https://github.com/Relax121/GMsg/releases)

Turn off Windows **Do not disturb** to receive GMsg cards. To show only GMsg cards, open **Windows Settings → System → Notifications → app**, turn off that source's **Show notification banners** option and keep its notifications enabled in Notification Center. Enable system notifications in Feishu, DingTalk, QQ or your browser where the application offers that option. [Windows notification settings](https://support.microsoft.com/windows/notifications-and-do-not-disturb-in-windows-feeca47f-0baf-5680-16f0-8801db1a8466)

To update the preview, quit and replace the EXE. To update the installed version, run the newer setup. Remove an installed package from **Settings → Apps → Installed apps**.

## Commands

```powershell
.\dist\gmsg.exe --settings
.\dist\gmsg.exe --demo
.\dist\gmsg.exe --toggle
.\dist\gmsg.exe --background
.\dist\gmsg.exe --quit
```

While Windows 11 **Do not disturb** is active, GMsg closes visible cards and pauses new cards and sample previews. Turning it off resumes newly arriving notifications. Use **Win+N** to review earlier notifications. On builds where the Do not disturb state is unavailable, GMsg still checks supported Focus sessions, presentations and full-screen windows. You can also pause live notifications from the tray. [Windows Do not disturb](https://support.microsoft.com/windows/notifications-and-do-not-disturb-in-windows-feeca47f-0baf-5680-16f0-8801db1a8466)

## Measured performance

Baseline measured on December 2, 2026, using installed internal build `0.1.4` on one Windows 11 x64 machine (build 26200, Intel Core i7‑12700H, 150% scaling).

| Installed app scenario | Samples | Working set | Private commit |
| --- | ---: | ---: | ---: |
| Background idle, stable after trimming | 40 readings across two intervals | 0.70–1.36 MiB | 7.95–8.34 MiB |
| System notification card becomes visible, settings closed | 15 notifications | 13.5–23.6 MiB | 12.7–14.0 MiB |
| Settings open, no cards | 8 readings | 32.7 MiB | 8.0 MiB |

**195 ms median for a real Windows notification.** With settings closed, five rounds of three synthetic notifications were submitted through Windows PowerShell and received through the system listener. From submission to the card window reporting visible, the range was 166–234 ms. The measurement ends before animation completion and excludes delivery over the source app's network. [Method and raw measurements](docs/performance.md)

## Privacy

Rust calls Win32, Direct2D and DirectWrite through `windows-rs`. The tray process waits on the message loop at rest. Only visual preferences are persisted. Message content stays in memory while the card or pending arrival needs it.

## Windows API limits

The notification listener exposes the notification source and visual content. It has no supported interface for suppressing another app's banner before presentation or replaying its private toast click arguments. Use **Win+N** to click the original toast when you need the exact conversation. Availability depends on Windows, each producer and its notification settings. [Microsoft notification listener documentation](https://learn.microsoft.com/en-us/windows/apps/develop/notifications/app-notifications/notification-listener)

## Develop

Install stable Rust for `x86_64-pc-windows-msvc`, MSVC C++ Build Tools and the Windows SDK. From the repository root:

```powershell
rustup component add rustfmt
.\scripts\check.ps1
.\scripts\package.ps1
```

The public version comes from `Cargo.toml`. The Windows MSIX deployment number increments independently so local test builds can be upgraded in place. Rebuild the GMsg media with `./scripts/readme-media.ps1` and Python with Pillow. See the [product notes](docs/product/README.md), [architecture](docs/architecture/README.md), [verification guide](docs/verification.md) and [contributing guide](CONTRIBUTING.md).

GMsg takes its repository presentation and lightweight design cues from [ftop](https://github.com/Nongfsq/ftop). The Windows implementation and artwork were created for this project. See [MIT license](LICENSE).
