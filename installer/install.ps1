<#
.SYNOPSIS
    One-line Windows installer for VoiceLink (https://github.com/cryptypus/Voicelink).
    Run directly from PowerShell:
        irm https://raw.githubusercontent.com/cryptypus/Voicelink/main/installer/install.ps1 | iex
#>
param(
    [int]$UdpPort = 48000,
    [int]$P2pPort = 48001,
    [switch]$SkipLaunch
)

$ErrorActionPreference = "Stop"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$Repo = "cryptypus/Voicelink"
$InstallDir = Join-Path $env:LOCALAPPDATA "VoiceLink"
$TargetExe = Join-Path $InstallDir "voicelink.exe"

Write-Host ""
Write-Host "  VoiceLink Installer  (https://github.com/$Repo)" -ForegroundColor Cyan
Write-Host "  ------------------------------------------------------------" -ForegroundColor DarkGray

# Stop any running VoiceLink before updating
Get-Process -Name "voicelink" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 300

New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null

# Check for a local prebuilt binary first (when run from a cloned repo or portable ZIP)
$LocalExe = $null
if ($PSScriptRoot) {
    $RepoRoot = Split-Path -Parent $PSScriptRoot
    foreach ($cand in @(
        (Join-Path $PSScriptRoot "voicelink.exe"),
        (Join-Path $RepoRoot "target\release\voicelink.exe")
    )) {
        if (Test-Path $cand) {
            $LocalExe = $cand
            break
        }
    }
}

if ($LocalExe) {
    Write-Host "  [1/3] Installing local binary..." -ForegroundColor White
    Copy-Item -Path $LocalExe -Destination $TargetExe -Force
} else {
    $DownloadUrl = "https://github.com/$Repo/releases/latest/download/voicelink.exe"
    $ChecksumsUrl = "https://github.com/$Repo/releases/latest/download/SHA256SUMS.txt"
    Write-Host "  [1/3] Downloading latest VoiceLink from GitHub Releases..." -ForegroundColor White

    $ExpectedHashes = @{}
    try {
        $SumsText = (Invoke-WebRequest -Uri $ChecksumsUrl -UseBasicParsing).Content
        foreach ($line in ($SumsText -split "`r?`n")) {
            if ($line -match '^\s*([0-9a-fA-F]{64})\s+\*?(.+?)\s*$') {
                $ExpectedHashes[$Matches[2]] = $Matches[1].ToLowerInvariant()
            }
        }
    } catch {
        # Older releases may not publish SHA256SUMS.txt yet
    }

    $Downloaded = $false
    try {
        Invoke-WebRequest -Uri $DownloadUrl -OutFile $TargetExe -UseBasicParsing
        if ($ExpectedHashes.ContainsKey("voicelink.exe")) {
            $Actual = (Get-FileHash -Path $TargetExe -Algorithm SHA256).Hash.ToLowerInvariant()
            if ($Actual -ne $ExpectedHashes["voicelink.exe"]) {
                Remove-Item -Force $TargetExe -ErrorAction SilentlyContinue
                throw "SHA-256 verification failed for voicelink.exe!"
            }
            Write-Host "  [OK]  Verified SHA-256 checksum for voicelink.exe." -ForegroundColor Green
        }
        $Downloaded = $true
    } catch {
        # Fallback to portable ZIP asset if raw voicelink.exe isn't uploaded
        $ZipName = "voicelink-windows-x64-portable.zip"
        $ZipUrl = "https://github.com/$Repo/releases/latest/download/$ZipName"
        $TmpZip = Join-Path $env:TEMP "voicelink-portable.zip"
        $TmpDir = Join-Path $env:TEMP "voicelink-extract"
        Write-Host "        Trying portable ZIP release..." -ForegroundColor DarkGray
        try {
            Invoke-WebRequest -Uri $ZipUrl -OutFile $TmpZip -UseBasicParsing
            if ($ExpectedHashes.ContainsKey($ZipName)) {
                $Actual = (Get-FileHash -Path $TmpZip -Algorithm SHA256).Hash.ToLowerInvariant()
                if ($Actual -ne $ExpectedHashes[$ZipName]) {
                    Remove-Item -Force $TmpZip -ErrorAction SilentlyContinue
                    throw "SHA-256 verification failed for $ZipName!"
                }
                Write-Host "  [OK]  Verified SHA-256 checksum for $ZipName." -ForegroundColor Green
            }
            if (Test-Path $TmpDir) { Remove-Item -Recurse -Force $TmpDir }
            Expand-Archive -Path $TmpZip -DestinationPath $TmpDir -Force
            Copy-Item -Path (Join-Path $TmpDir "voicelink.exe") -Destination $TargetExe -Force
            Remove-Item -Force $TmpZip -ErrorAction SilentlyContinue
            Remove-Item -Recurse -Force $TmpDir -ErrorAction SilentlyContinue
            $Downloaded = $true
        } catch {
            $Downloaded = $false
        }
    }

    if (-not $Downloaded) {
        Write-Host ""
        Write-Host "  [!] Could not download a published release from GitHub yet." -ForegroundColor Red
        Write-Host "      Check https://github.com/$Repo/releases (a new build may still be finishing)." -ForegroundColor Yellow
        Write-Host ""
        return
    }
}

# Create Start Menu & Desktop shortcuts
Write-Host "  [2/3] Creating Start Menu & Desktop shortcuts..." -ForegroundColor White
$WshShell = New-Object -ComObject WScript.Shell
$StartMenuDir = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\VoiceLink"
New-Item -ItemType Directory -Force -Path $StartMenuDir | Out-Null

foreach ($LinkPath in @(
    (Join-Path $StartMenuDir "VoiceLink.lnk"),
    (Join-Path ([Environment]::GetFolderPath("Desktop")) "VoiceLink.lnk")
)) {
    $Shortcut = $WshShell.CreateShortcut($LinkPath)
    $Shortcut.TargetPath = $TargetExe
    $Shortcut.WorkingDirectory = $InstallDir
    $Shortcut.Description = "VoiceLink - Encrypted Low-Latency Virtual Microphone"
    $Shortcut.Save()
}

# Add Windows Firewall rule automatically if running as Administrator
Write-Host "  [3/3] Checking firewall & virtual microphone..." -ForegroundColor White
$IsAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(
    [Security.Principal.WindowsBuiltInRole]::Administrator
)
if ($IsAdmin) {
    $RuleName = "VoiceLink Audio (UDP $UdpPort-$P2pPort)"
    $Existing = Get-NetFirewallRule -DisplayName $RuleName -ErrorAction SilentlyContinue
    if (-not $Existing) {
        New-NetFirewallRule -DisplayName $RuleName `
            -Direction Inbound -Protocol UDP -LocalPort @($UdpPort, $P2pPort) -Action Allow -Profile Any | Out-Null
    }
    Write-Host "  [OK]  Windows Firewall allows inbound UDP $UdpPort and $P2pPort." -ForegroundColor Green
} else {
    Write-Host "  [i]   On the Receiver/Host PC, allow UDP $UdpPort-$P2pPort in an Admin PowerShell if blocked:" -ForegroundColor Yellow
    Write-Host "        New-NetFirewallRule -DisplayName 'VoiceLink Audio (UDP $UdpPort-$P2pPort)' -Direction Inbound -Protocol UDP -LocalPort $UdpPort,$P2pPort -Action Allow" -ForegroundColor DarkGray
}

# Check for VB-CABLE
$AudioDevices = Get-CimInstance Win32_SoundDevice -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Name
if ($AudioDevices -match "VB-Audio") {
    Write-Host "  [OK]  VB-CABLE Virtual Audio Device detected!" -ForegroundColor Green
} else {
    Write-Host "  [i]   VB-CABLE not detected (needed on the Receiver PC so apps see a virtual mic):" -ForegroundColor Yellow
    Write-Host "        https://vb-audio.com/Cable/" -ForegroundColor Cyan
}

Write-Host ""
Write-Host "  Installed VoiceLink to: $TargetExe" -ForegroundColor Green
if (-not $SkipLaunch) {
    Write-Host "  Launching VoiceLink..." -ForegroundColor Cyan
    Start-Process -FilePath $TargetExe
}
Write-Host ""
