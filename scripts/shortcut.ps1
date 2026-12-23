# Adds a "Busycrab" shortcut to the Start menu: opens the app and starts the tray icon if it is not running.
$root = Split-Path $PSScriptRoot
$path = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Busycrab.lnk'
$s = (New-Object -ComObject WScript.Shell).CreateShortcut($path)
$s.TargetPath = Join-Path $root 'tray\busycrab.exe'
$s.Arguments = '--open'
$s.WorkingDirectory = Join-Path $root 'tray'
$s.Save()
Write-Output $path
