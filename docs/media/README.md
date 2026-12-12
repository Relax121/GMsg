# GMsg 演示素材

| 路径 | 包含内容 |
| --- | --- |
| [`branding/`](branding/) | 公用项目图标 `icon.png`、托盘图标 `tray.png` 和原始图稿 `logo-source.png` |
| [中文动图](v0.3.1/demo.zh-CN.gif) · [English GIF](v0.3.1/demo.en.gif) | 0.3.1 原生模拟通知，悬停展开、移开收起 |
| [`v0.3.0/`](v0.3.0/) | 由 0.3.0 原生程序导出的深色通用设置页 |
| [`v0.2.14/`](v0.2.14/) | 用 0.2.14 原生构建导出的外观页和合成通知堆叠动图 |
| [`v0.2.12/`](v0.2.12/) | 0.2.12 的默认设置截图、原生横幅对比、通知堆叠、五项功能演示和两项设置动图 |
| [`v0.2.12/source/`](v0.2.12/source/) | 用户提供的桌面背景原图，合成时取渐变区域 |
| [`v0.2.0/`](v0.2.0/) | 0.2.0 的历史演示，以及同尺度对比沿用的合成 Windows 横幅原始截图 |

README 动图与截图按版本存放在 `v<版本>/`。安装包使用的 Windows 图标另放在 [`packaging/Assets/`](../../packaging/Assets/)。0.2.14 使用原生外观页导出的 `settings.bgra`、卡片帧及 `stack.csv`，通知动图用纯色充当桌面背景。

在 Windows 桌面用 `gmsg.exe --export-media <目录>` 导出当前版本的原生设置、合成通知和时间轴。生成 0.2.12 桌面背景演示的脚本为 `./scripts/readme-media.ps1`，需要 Python、Pillow 和对应版本 `source/desktop-background.png`。

功能动图中的 Windows 和浏览器流程由 `scripts/readme_features.py` 合成并标注「流程示意」。合成 Windows 通知沿用 `v0.2.0/native-toast.png`。

## 生成 0.3.1 双语动图

在 Windows 上安装 Rust、Python 和 Pillow 后，从仓库根目录运行以下命令。导出功能仅在 preview 构建中启用，素材来自内置样张和原生堆叠动画。

```powershell
cargo run --locked --features preview --bin gmsg -- --export-readme .build-tools/readme-031
python scripts/readme_demo.py .build-tools/readme-031 0.3.1
```
