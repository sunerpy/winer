# Offline PowerShell regression tests. The only disk writes are dummy installer bytes in TEMP.
$ErrorActionPreference = "Stop"
$InstallerScript = Join-Path $PSScriptRoot "install.ps1"
$Cloud = "https://download.firlab.app/winer"
$Hub = "https://github.com/sunerpy/winer/releases"
$File = "winer_0.0.31_x64-setup.exe"
$Bytes = [Text.Encoding]::ASCII.GetBytes("test installer")
$Digest = [BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash($Bytes)).Replace("-", "").ToLowerInvariant()

function Invoke-RestMethod {
    param($Uri, $Headers, $TimeoutSec, $MaximumRedirection, [switch]$UseBasicParsing)
    $Calls.Add($Uri)
    if ($Uri -eq "$Cloud/latest.json") {
        if ($Case -eq "check-error") { throw "offline" }
        if ($Case -eq "bad-manifest") { return @{version = "../other"} }
    } elseif ($Uri -ne "$Hub/latest/download/latest.json") {
        throw "unexpected URL $Uri"
    } elseif ($Case -eq "github-names-r2") {
        # GitHub's latest.json since releases point the installer at R2: only .version is read.
        $Entry = @{url = "$Cloud/v0.0.31/$File"; signature = "sig"}
        return @{version = "0.0.31"; sha256 = $Digest; platforms = @{"windows-x86_64" = $Entry; "windows-x86_64-nsis" = $Entry}}
    }
    return @{version = "0.0.31"}
}

function Invoke-WebRequest {
    param($Uri, $OutFile, $TimeoutSec, $MaximumRedirection, [switch]$UseBasicParsing)
    $Calls.Add($Uri)
    if ($Case -eq "both-error" -or ($Case -eq "transfer-error" -and $Uri -eq "$Cloud/v0.0.31/$File")) {
        [IO.File]::WriteAllText($OutFile, "partial")
        throw "offline"
    }
    if ($Uri.EndsWith("/SHA256SUMS")) {
        $Text = "$Digest  $File"
        if ($Case -eq "bad-list") { $Text += "`n$Text" }
        [IO.File]::WriteAllText($OutFile, $Text)
    } elseif ($Uri.EndsWith("/$File")) {
        if ($Case -eq "bad-hash") { [IO.File]::WriteAllText($OutFile, "tampered") }
        else { [IO.File]::WriteAllBytes($OutFile, $Bytes) }
    } else { throw "unexpected URL $Uri" }
}

function Start-Process {
    param($FilePath, $ArgumentList, [switch]$Wait, [switch]$PassThru)
    $Calls.Add("install")
    if (!$Wait -or !$PassThru -or $ArgumentList -ne "/S" -or (Get-FileHash $FilePath).Hash -ne $Digest) {
        throw "unexpected install"
    }
    return @{ExitCode = 0}
}

function Test-Download {
    param($Case, $Expected, $Source = $null, $Pin = $null, [switch]$Fail)
    $Calls = [Collections.Generic.List[string]]::new()
    $env:WINER_DOWNLOAD_SOURCE = $Source
    $env:WINER_VERSION = $Pin
    $Failure = $null
    try { & $InstallerScript } catch { $Failure = $_.Exception.Message }
    if (($null -ne $Failure) -ne [bool]$Fail -or ($Calls -join ",") -cne ($Expected -join ",")) {
        throw "$Case got $($Calls -join ',') ($Failure), expected $($Expected -join ',')"
    }
    Write-Host "PASS $Case"
}

$Original = @{}
foreach ($Name in "PROCESSOR_ARCHITECTURE","WINER_DOWNLOAD_SOURCE","WINER_VERSION","TEMP") {
    $Original[$Name] = [Environment]::GetEnvironmentVariable($Name)
}
try {
    $env:PROCESSOR_ARCHITECTURE = "AMD64"
    $env:TEMP = [IO.Path]::GetTempPath()
    $C = "$Cloud/latest.json"
    $G = "$Hub/latest/download/latest.json"
    $CFiles = @("$Cloud/v0.0.31/SHA256SUMS", "$Cloud/v0.0.31/$File")
    $GFiles = @("$Hub/download/v0.0.31/SHA256SUMS", "$Hub/download/v0.0.31/$File")
    Test-Download "default" (@($C) + $CFiles + "install")
    Test-Download "github" (@($G) + $GFiles + "install") -Source "github"
    Test-Download "github-names-r2" (@($G) + $GFiles + "install") -Source "github"
    Test-Download "pin" ($CFiles + "install") -Pin "v0.0.31"
    Test-Download "pin-github" ($GFiles + "install") -Pin "0.0.31" -Source "github"
    Test-Download "check-error" (@($C,$G) + $GFiles + "install")
    Test-Download "bad-manifest" (@($C,$G) + $GFiles + "install")
    Test-Download "transfer-error" (@($C) + $CFiles + $GFiles + "install")
    Test-Download "bad-hash" (@($C) + $CFiles) -Fail
    Test-Download "bad-list" @($C, $CFiles[0]) -Fail
    Test-Download "both-error" @($C, $CFiles[0], $GFiles[0]) -Fail
    Test-Download "invalid-pin" @() -Pin "bad/../v" -Fail
    Test-Download "invalid-source" @() -Source "custom" -Fail
} finally {
    foreach ($Name in $Original.Keys) {
        [Environment]::SetEnvironmentVariable($Name, $Original[$Name])
    }
}
