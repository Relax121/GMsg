<p align="center"><img src="docs/media/icon.png" width="104" alt="GMsg app icon"></p>
<h1 align="center">GMsg</h1>
<p align="center"><b>Keep notifications in one corner.</b><br>Compact Windows notifications for work on a small laptop screen.</p>
<p align="center"><a href="README.zh-CN.md">中文说明</a> · <a href="#download">Download</a> · <a href="#use">Use</a> · <a href="#performance">Performance</a> · <a href="LICENSE">MIT License</a></p>

![GMsg cards arrive, stack and fade](docs/media/live.gif)

When you work on a small Windows laptop without an external monitor, a system banner can cover what you are reading or editing. GMsg fits the source, sender and message into a short card. The active app keeps keyboard focus. Press **Win + N** to review earlier messages.

![Same test message in a native Windows banner and a GMsg card](docs/media/native-comparison.png)

The captured Windows banner is 113 DIP tall in this example. The GMsg two-line card is 50 DIP. The first-run default is a 34 DIP single-line card. Native banner height varies with the app, content and system settings.

## Download

| File | Use |
| --- | --- |
| `GMsg-<version>-x64-Setup.exe` | One-click Windows 11 x64 installer with live notifications |
| `GMsg-<version>-x64-Setup.exe.sha256` | Installer checksum |
| `LICENSE.txt` | MIT license |

Get the files from [GitHub Releases](https://github.com/Relax121/GMsg/releases/latest). For the test installer, approve the certificate prompt. If GMsg displays **通知访问**, select it and allow access in the Windows prompt. The button disappears once GMsg is connected. Run newer installers to upgrade. Uninstall from **Settings → Apps → Installed apps**. [Installer and checksums](dist/README.md)

## Use

1. Turn off Windows **Do not disturb**. Send a new message and confirm it appears under **Win + N** and in GMsg.
2. To show only GMsg cards, click **系统通知设置** to open Windows notification settings. Open the source app and turn off **Show notification banners**. Keep the app's notifications and Notification Center enabled. [Windows notification settings](https://support.microsoft.com/windows/notifications-and-do-not-disturb-in-windows-feeca47f-0baf-5680-16f0-8801db1a8466)
3. Open settings from the tray. Drag the sliders to update the corner cards or show a sample if the corner is empty. Background opacity is easiest to see over a light window or a patterned wallpaper. Close the window with × to save preferences and keep GMsg in the tray. The installed app can start at sign-in using **开机自启**. **检查更新** opens the GitHub Releases page in your browser.

Hover to keep a card in place and pause its countdown. Move away to resume the remaining time. Right-click closes the card. After the 300 ms click guard, left-click a live card to open the original notification when GMsg finds a unique match in Windows Notification Center. Otherwise, Notification Center stays open for you to choose. The sender decides which conversation or content opens. While GMsg can read an active Do not disturb state, it closes the visible cards and pauses new cards and samples.

![GMsg settings and sample](docs/media/settings.png)

### App support

QQ, Feishu and DingTalk work when the client sends Windows system notifications. Chrome or Edge web notifications need site permission and delivery to Windows Notification Center. The same test applies to calendar and mail. Windows PowerShell and Windows Terminal were used to exercise the listener with synthetic messages. Private pop-ups drawn by other apps are outside the Windows listener. [Microsoft notification listener](https://learn.microsoft.com/windows/apps/develop/notifications/app-notifications/notification-listener)

| Setting | Options |
| --- | --- |
| Density | 34 DIP single-line by default or 50 DIP two-line |
| Width | 200–480 DIP, 276 by default |
| Duration | 2.0–8.0 seconds in 0.1 second steps |
| Background opacity | 40%–100%, applies to the card background |
| Placement | Bottom right by default, with three other corners and top center, 14 DIP from the work area |
| Stack | Up to three visible cards. New cards work around the hovered card. If full, the oldest card without the pointer fades first |

![Width, density and opacity examples](docs/media/sizes.png)

[Wide card over a document](docs/media/large.png)

## Performance

Baseline measured on December 2, 2026, with installed internal build `0.1.4` on one Windows 11 x64 PC (build 26200, Intel Core i7‑12700H, 150% scaling).

| Scenario | Samples | Working set | Private commit |
| --- | ---: | ---: | ---: |
| Background idle, stable after trimming | 40 readings | 0.70–1.36 MiB | 7.95–8.34 MiB |
| System notification becomes visible, settings closed | 15 notifications | 13.5–23.6 MiB | 12.7–14.0 MiB |
| Settings open, no cards | 8 readings | 32.7 MiB | 8.0 MiB |

The median was **195 ms** for 15 synthetic messages received through the Windows system notification channel. Timing ran from submission to Windows to the card window reporting visible. The sample range was 166–234 ms. Source-app network delivery and animation completion were outside the measurement. [Method and raw data](docs/performance.md)

GMsg uses Rust, Win32, Direct2D and DirectWrite. Only visual preferences are saved. Message bodies stay in memory while needed. The update button opens GitHub in the browser when clicked. The app makes no scheduled network requests.

## Files and development

| Path | Contents |
| --- | --- |
| `src/` | Configuration, card lifecycle, native listener, renderer, settings, startup and installer |
| `packaging/` | MSIX manifest and package assets |
| `scripts/` | Checks, packaging, smoke tests and media export |
| [`docs/`](docs/README.md) | Architecture, verification, release notes, performance and screenshots |
| [`dist/`](dist/README.md) | Installer and checksum documentation |

Install the Rust MSVC toolchain, C++ Build Tools and the Windows SDK. Run `./scripts/check.ps1` for validation or `./scripts/package.ps1` for a signed local test installer. [Contributing](CONTRIBUTING.md)

The documentation layout draws on [frun](https://github.com/Nongfsq/frun/blob/main/README.zh-CN.md) and the presentation on [ftop](https://github.com/Nongfsq/ftop). GMsg is released under the [MIT license](LICENSE).
