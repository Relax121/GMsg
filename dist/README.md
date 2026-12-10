# Windows 11 x64 安装包

[GMsg 0.2.14 发布页](https://github.com/Relax121/GMsg/releases/tag/v0.2.14)包含安装器 `GMsg-0.2.14-x64-Setup.exe`、同名 `.exe.sha256` 校验文件和 MIT 许可证 `LICENSE.txt`。

在下载目录运行以下命令，将输出与校验文件首列核对。

```powershell
Get-FileHash .\GMsg-0.2.14-x64-Setup.exe -Algorithm SHA256
```

| 路径 | 包含内容 |
| --- | --- |
| `dist/release/` | 待上传到 GitHub Releases 的安装器、SHA-256 校验值和许可证 |
| `dist/local-upgrade/<版本>/` | 按版本保存的本地升级安装器、校验值和许可证 |
| `dist/` | 完整本地测试产物，包括便携预览 ZIP、独立 MSIX、可执行文件和校验汇总 |

从仓库根目录运行 `./scripts/package.ps1 -ReleaseOnly` 生成发布附件。要按版本保存本地升级包，可加上 `-OutputDirectory 'dist/local-upgrade/0.2.14'`。运行 `./scripts/package.ps1` 可生成完整的本地测试产物。

默认打包配置使用本地测试证书。首次安装时，按 Windows 提示确认是否信任该证书。[安装步骤](../README.md#安装与授权)
