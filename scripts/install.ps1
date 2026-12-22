# Installs winer for the current Windows user without elevation. Keep this file ASCII
# for Windows PowerShell 5.1. WINER_VERSION pins a release, e.g. "0.0.30".
# WINER_DOWNLOAD_SOURCE=github uses GitHub only for the entire install.
$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

if ($env:PROCESSOR_ARCHITECTURE -notin @("AMD64", "ARM64")) {
  throw "winer needs 64-bit Windows; this is $env:PROCESSOR_ARCHITECTURE"
}
if ($env:WINER_DOWNLOAD_SOURCE -and $env:WINER_DOWNLOAD_SOURCE -notin @("auto", "github")) {
  throw "WINER_DOWNLOAD_SOURCE must be auto or github"
}

$Mirror = "https://download.firlab.app/winer"
$Releases = "https://github.com/sunerpy/winer/releases"
$VersionPattern = '\A[0-9]+\.[0-9]+\.[0-9]+\z'
$Version = $env:WINER_VERSION -replace '^v', ''
if ($env:WINER_VERSION -and $Version -notmatch $VersionPattern) {
  throw "invalid WINER_VERSION"
}

$Sources = @("github")
if ($env:WINER_DOWNLOAD_SOURCE -ne "github") { $Sources = @("cloudflare", "github") }
$TempDir = New-Item -ItemType Directory -Path (Join-Path $env:TEMP ("winer-" + [Guid]::NewGuid()))
try {
  foreach ($Source in $Sources) {
    $Cloudflare = $Source -eq "cloudflare"
    $Manifest = "$Releases/latest/download/latest.json"
    $Root = "$Releases/download"
    $Options = @{UseBasicParsing = $true}
    if ($Cloudflare) {
      $Manifest = "$Mirror/latest.json"
      $Root = $Mirror
      $Options.MaximumRedirection = 0
    }

    # Once selected, even a retry downloads exactly this version. Never use a URL
    # supplied by a manifest as a command or an arbitrary download destination.
    try {
      if (!$Version) {
        $Latest = Invoke-RestMethod -Uri $Manifest -TimeoutSec 10 @Options
        if ($Latest.version -isnot [string] -or $Latest.version -notmatch $VersionPattern) {
          throw "invalid release manifest"
        }
        $Version = $Latest.version
      }
      $Asset = "winer_${Version}_x64-setup.exe"
      $BaseUrl = "$Root/v$Version"
      $Installer = Join-Path $TempDir $Asset
      $Checksums = Join-Path $TempDir "SHA256SUMS"
      Write-Host "Downloading winer $Version from $(([uri]$Root).Host) ..."
      Invoke-WebRequest -Uri "$BaseUrl/SHA256SUMS" -OutFile $Checksums -TimeoutSec 15 @Options
    } catch {
      if (!$Cloudflare) { throw }
      Write-Warning "Could not reach the winer mirror. Trying GitHub."
      continue
    }

    $Pattern = '^([0-9a-fA-F]{64})\s+\*?' + [Regex]::Escape($Asset) + '$'
    $Entries = @(Get-Content -LiteralPath $Checksums | Where-Object { $_ -cmatch $Pattern })
    if ($Entries.Count -ne 1) { throw "missing or ambiguous checksum for $Asset" }
    $Expected = ($Entries[0] -split '\s+')[0]

    try {
      Invoke-WebRequest -Uri "$BaseUrl/$Asset" -OutFile $Installer -TimeoutSec 300 @Options
    } catch {
      if (!$Cloudflare) { throw }
      Write-Warning "Installer download failed. Retrying the same version from GitHub."
      continue
    }
    if ((Get-FileHash -LiteralPath $Installer -Algorithm SHA256).Hash -ne $Expected) {
      throw "checksum mismatch for $Asset; nothing was installed"
    }

    Write-Host "Checksum verified. Installing ..."
    $Setup = Start-Process -FilePath $Installer -ArgumentList "/S" -Wait -PassThru
    if ($Setup.ExitCode -ne 0) { throw "the installer exited with code $($Setup.ExitCode)" }
    Write-Host "winer $Version is installed. Start it from the Start menu."
    break
  }
} finally {
  Remove-Item -Recurse -Force $TempDir -ErrorAction SilentlyContinue
}
