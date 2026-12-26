<#
.SYNOPSIS
    Cleanly uninstalls VoiceLink, its shortcuts, and any VoiceLink Windows Firewall rule.
    Run directly from PowerShell:
        irm https://raw.githubusercontent.com/cryptypus/Voicelink/main/installer/uninstall.ps1 | iex
#>
$ErrorActionPreference = "SilentlyContinue"

Get-Process -Name "voicelink" | Stop-Process -Force
Start-Sleep -Milliseconds 300

$InstallDir = Join-Path $env:LOCALAPPDATA "VoiceLink"
$StartMenuDir = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\VoiceLink"
$DesktopLink = Join-Path ([Environment]::GetFolderPath("Desktop")) "VoiceLink.lnk"

if (Test-Path $InstallDir) { Remove-Item -Recurse -Force $InstallDir }
if (Test-Path $StartMenuDir) { Remove-Item -Recurse -Force $StartMenuDir }
if (Test-Path $DesktopLink) { Remove-Item -Force $DesktopLink }

Remove-NetFirewallRule -DisplayName "VoiceLink*" -ErrorAction SilentlyContinue

Write-Host "[OK] VoiceLink uninstalled." -ForegroundColor Green
