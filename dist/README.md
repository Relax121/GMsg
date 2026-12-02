# Windows 11 x64 下载

| 文件 | 用途 |
| --- | --- |
| `GMsg-<版本>-x64-Setup.exe` | 双击安装真实通知版，按提示确认并授权 |
| `GMsg-<版本>-x64-Setup.exe.sha256` | 安装器的 SHA-256 校验值 |
| `LICENSE.txt` | MIT 许可证 |

从仓库根目录运行 `./scripts/package.ps1 -ReleaseOnly` 会将发布附件生成到 `dist/release`。GitHub 会另行提供自动生成的源码存档。运行 `./scripts/package.ps1` 可生成完整本地测试文件，包括便携版和独立 MSIX。安装与权限见[中文说明](../README.zh-CN.md)。 [GitHub Releases](https://github.com/Relax121/GMsg/releases)
