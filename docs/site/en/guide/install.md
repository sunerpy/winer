# Install

winer needs 64-bit Windows 10 or 11. It uses WebView2, which Windows 10 and 11 normally have; the
installer downloads it when it is missing. winer installs for the current user and needs no
administrator rights to install.

## One command

Run this in PowerShell. It downloads from `download.firlab.app` (FirLab's download domain, served
by Cloudflare R2) first and uses GitHub if the connection fails.

```powershell
try { $s = Invoke-RestMethod https://download.firlab.app/winer/install.ps1 -TimeoutSec 10 -MaximumRedirection 0 -ErrorAction Stop } catch { $s = Invoke-RestMethod https://github.com/sunerpy/winer/releases/latest/download/install.ps1 -ErrorAction Stop }; & ([scriptblock]::Create($s))
```

The script downloads the latest installer, checks its SHA-256 against the `SHA256SUMS` of the same
release from the same source and installs silently only when it matches; otherwise it stops and
installs nothing.

To use GitHub directly, run this in a new PowerShell window. The choice applies to that session
and leaves the app's update preference unchanged.

```powershell
$env:WINER_DOWNLOAD_SOURCE = "github"; Invoke-RestMethod https://github.com/sunerpy/winer/releases/latest/download/install.ps1 -ErrorAction Stop | Invoke-Expression
```

To pin a version, set `WINER_VERSION` and use that version's own script.

```powershell
$env:WINER_VERSION = "0.0.1"
Invoke-RestMethod https://github.com/sunerpy/winer/releases/download/v0.0.1/install.ps1 | Invoke-Expression
```

## Installer

Choose a download source on this page or get `winer_<version>_x64-setup.exe` directly from
[GitHub Releases](https://github.com/sunerpy/winer/releases) and run it.

The installer has no code-signing certificate, so Windows shows "Windows protected your PC": choose
**More info**, then **Run anyway**. Some antivirus software may flag it, because winer reads another
program's (the client's) local API.

## Verify a download

Every release carries `SHA256SUMS` and a GitHub build attestation for each file. To check a manual
download:

```powershell
Get-FileHash .\winer_0.0.1_x64-setup.exe -Algorithm SHA256
```

Compare the result with the line for that file in `SHA256SUMS`. With the GitHub CLI you can also
confirm that winer's release workflow built the file:

```bash
gh attestation verify winer_0.0.1_x64-setup.exe --repo sunerpy/winer \
  --signer-workflow sunerpy/winer/.github/workflows/release.yml
```

## Update

**Settings › About › Download source** sets where updates come from. The default, **Auto
(Cloudflare first)**, checks for a new version and downloads the installer from
`download.firlab.app`. If the check fails, winer asks GitHub; if the download is interrupted or the
installer fails its signature check, winer downloads the same version from GitHub once. With
**GitHub**, checks and downloads use GitHub only. Either way the installer is checked against the
public key built into winer, and if the signature still fails the update stops and nothing is
installed. Changing sources keeps an installer that is already verified and waiting for a restart.

Version 0.0.30 and earlier have no such setting: they read the version manifest from GitHub and
download the installer from `download.firlab.app`, as the manifest says. If that download fails, get
the installer on this page and run it manually.

winer checks for updates 20 seconds after it starts and every 6 hours while it runs. When there is
a new version, it downloads it in the background and verifies its signature, with the progress at
the right of the title bar; once it is ready, the title bar shows **Restart to update**, and one
click installs it silently and opens winer again. Until you click it, the new version waits: winer
never restarts by itself. **Settings › About** checks on demand.

To update by hand instead, turn off **Check for updates automatically** in **Settings › About** (it
is on by default): winer then connects to the update server only when you click **Check for
updates**; for a new version, choose **Update now** to download it, then **Restart and update** to
install it. Every update is signed, and winer installs only an update whose signature verifies
against the public key built into it.

## Uninstall

First choose **Turn off the in-client features** on the **In-client** page, which removes the plugin
and the `version.dll` link winer created; then uninstall winer from Windows **Settings › Apps ›
Installed apps**. Settings live in `%APPDATA%\app.winer.desktop\settings.json`, and the logs, the
history cache and the Pengu Loader winer ships in `%LOCALAPPDATA%\app.winer.desktop`. Ticking "Delete
the application data" while uninstalling removes both folders; otherwise delete them by hand if you
no longer need them.
