# 安装

需要 64 位 Windows 10 或 11。winer 依赖系统自带的 WebView2，Windows 10 和 11 一般已经装好；缺少时安装程序会
自动下载。安装只装到当前用户，不需要管理员权限。

## 一行命令

在 PowerShell 里运行以下命令。默认先从 `download.firlab.app`（FirLab 的下载域名，由 Cloudflare R2 提供）下载，
连接失败时会自动改用 GitHub。

```powershell
try { $s = Invoke-RestMethod https://download.firlab.app/winer/install.ps1 -TimeoutSec 10 -MaximumRedirection 0 -ErrorAction Stop } catch { $s = Invoke-RestMethod https://github.com/sunerpy/winer/releases/latest/download/install.ps1 -ErrorAction Stop }; & ([scriptblock]::Create($s))
```

脚本会下载最新版本的安装包，按同一来源、同一版本里的 `SHA256SUMS` 校验 SHA-256，校验通过后才静默安装；不通过
就停下，什么都不装。

若要直接使用 GitHub，请在新开的 PowerShell 窗口中运行以下命令。该选择在当前窗口内生效，不影响应用内的下载源。

```powershell
$env:WINER_DOWNLOAD_SOURCE = "github"; Invoke-RestMethod https://github.com/sunerpy/winer/releases/latest/download/install.ps1 -ErrorAction Stop | Invoke-Expression
```

若要安装指定版本，请设置 `WINER_VERSION` 并使用对应的脚本。

```powershell
$env:WINER_VERSION = "0.0.1"
Invoke-RestMethod https://github.com/sunerpy/winer/releases/download/v0.0.1/install.ps1 | Invoke-Expression
```

## 安装包

可在本页选择下载源，也可以直接在 [GitHub Releases](https://github.com/sunerpy/winer/releases) 下载 `winer_<版本>_x64-setup.exe`，双击运行。

安装包没有代码签名证书，所以 Windows 会显示「Windows 已保护你的电脑」：点 **更多信息**，再点 **仍要运行**。
部分杀毒软件可能误报，原因是 winer 会读取另一个程序（客户端）的本地接口。

## 校验下载的文件

每个版本都附带 `SHA256SUMS`，以及 GitHub 为每个文件生成的构建证明。手动下载时可以这样核对：

```powershell
Get-FileHash .\winer_0.0.1_x64-setup.exe -Algorithm SHA256
```

把结果和 `SHA256SUMS` 里同名文件的那一行对比。装有 GitHub CLI 时，还可以确认文件确实由 winer 的发布流程构建：

```bash
gh attestation verify winer_0.0.1_x64-setup.exe --repo sunerpy/winer \
  --signer-workflow sunerpy/winer/.github/workflows/release.yml
```

## 更新

在 **设置 › 关于 › 下载源** 中选择更新从哪里下载。默认的 **自动（Cloudflare 优先）** 先从 `download.firlab.app`
检查版本、下载安装包。检查失败时改问 GitHub；下载中断或安装包签名校验未通过时，从 GitHub 重新下载同一版本一次。
选择 **GitHub** 后，检查和下载都只用 GitHub。两处的安装包都按 winer 内置的公钥校验签名，仍不通过就停止更新，不会
安装。切换来源不影响已经验签、等待重启的安装包。

0.0.30 及更早的版本没有这项设置：它们从 GitHub 读取版本清单，再按清单从 `download.firlab.app` 下载安装包。无法
连接时，可以在本页下载安装包手动升级。

winer 启动 20 秒后检查一次更新，运行期间每 6 小时再检查一次。发现新版本就在后台下载并校验签名，窗口标题栏右侧显示
下载进度；下载完成后显示 **重启以更新**，点一下 winer 就会静默安装并重新打开。不点时，新版本一直等到你点它为止，
winer 不会自己重启。也可以在 **设置 › 关于** 里手动检查。

不想自动更新时，在 **设置 › 关于** 关掉 **自动检查更新**（默认开启）：之后 winer 只在你点 **检查更新** 时连接
更新服务器，发现新版本后点 **立即更新** 下载，再点 **重启并更新** 安装。每个更新包都有签名，winer 只会安装签名能用
内置公钥验证通过的版本。

## 卸载

先在 **客户端增强** 页点 **停用客户端增强**，winer 会移除插件和它创建的 `version.dll` 链接；然后在 Windows 的
**设置 › 应用 › 已安装的应用** 里卸载 winer。设置文件保存在 `%APPDATA%\app.winer.desktop\settings.json`，日志、
战绩缓存和自带的 Pengu Loader 在 `%LOCALAPPDATA%\app.winer.desktop`。卸载时勾选「删除应用程序数据」会把这两个文件夹
一起删除；没勾选的话，不再需要时可以手动删除。
