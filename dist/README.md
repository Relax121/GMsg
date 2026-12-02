# Windows 11 安装包

| 路径 | 包含内容 |
| --- | --- |
| `dist/release/` | 待上传到 GitHub Releases 的安装器、SHA-256 校验值和许可证 |
| `dist/local-upgrade/<版本>/` | 按版本保存的本地升级安装器、SHA-256 校验值和许可证 |
| `dist/` 下的完整测试产物 | 便携预览 ZIP、独立 MSIX、可执行文件和校验汇总 |

0.2.12 的本地升级包位于 `dist/local-upgrade/0.2.12/`。安装器为 `GMsg-0.2.12-x64-Setup.exe`，校验值在同名的 `.exe.sha256` 中，许可证为 `LICENSE.txt`。同目录的中文 README 提供安装和校验步骤。在安装包目录运行以下命令，将输出与校验文件中首列的 SHA-256 核对。

```powershell
Get-FileHash .\GMsg-0.2.12-x64-Setup.exe -Algorithm SHA256
```

从仓库根目录运行 `./scripts/package.ps1 -ReleaseOnly` 生成 `dist/release/` 的发布附件。要按版本保存本地升级包，可以加上 `-OutputDirectory 'dist/local-upgrade/0.2.12'`。运行 `./scripts/package.ps1` 生成完整的本地测试产物。

本地测试包使用测试证书，首次安装时按 Windows 提示确认。公开发布附件和自动生成的源码存档由 GitHub Releases 提供。[安装步骤](../README.md#下载和安装) · [GitHub Releases](https://github.com/Relax121/GMsg/releases)
