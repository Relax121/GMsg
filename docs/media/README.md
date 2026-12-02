# GMsg 演示素材

| 路径 | 包含内容 |
| --- | --- |
| [`branding/`](branding/) | 公用项目图标 `icon.png`、托盘图标 `tray.png` 和原始图稿 `logo-source.png` |
| [`v0.2.12/`](v0.2.12/) | 0.2.12 的默认设置截图、原生横幅对比、通知堆叠、五项功能演示和两项设置动图 |
| [`v0.2.12/source/`](v0.2.12/source/) | 用户提供的桌面背景原图，合成时取渐变区域 |
| [`v0.2.0/`](v0.2.0/) | 0.2.0 的历史演示，以及同尺度对比沿用的合成 Windows 横幅原始截图 |

新版本的 README 动图与截图放在 `v<版本>/`，素材原图放在该版本的 `source/`。安装包使用的 Windows 图标另放在 [`packaging/Assets/`](../../packaging/Assets/)。

在交互式 Windows 桌面安装 Python 和 Pillow 后，从仓库根目录运行 `./scripts/readme-media.ps1`。脚本使用当前版本的原生设置界面、原生卡片渲染和合成通知生成媒体。原生导出中间帧写到 `.build-tools/media-frames/<版本>/`，合成后的 PNG 和 GIF 写到对应的版本目录。

功能动图中的 Windows 和浏览器流程由 `scripts/readme_features.py` 合成并标注「流程示意」。合成 Windows 通知沿用 `v0.2.0/native-toast.png`。
