# Tries the finished program on a real Windows: it must open, and change places with a new version as the update button
# does it. A new version that does not work must give the old one back.
param([string]$Built)
$ErrorActionPreference = 'Stop'

$home_folder = Join-Path $env:RUNNER_TEMP 'try'
$env:APPDATA = Join-Path $home_folder 'data'
$updates = Join-Path $home_folder 'updates'
$program = Join-Path $home_folder 'video_app.exe'
New-Item -ItemType Directory -Force $updates, $env:APPDATA | Out-Null

function Change($next) {
    Copy-Item $Built $program -Force
    Copy-Item $Built "$updates/previous.exe" -Force
    Copy-Item $next "$updates/next.exe" -Force
    '{"coming":{"commit":"c2","channel":"experimental","at":1,"words":["new"]}}' | Set-Content "$updates/updates.json"
    $helper = Start-Process "$updates/previous.exe" -ArgumentList '--finish-update', "`"$program`"" -PassThru
    if (-not $helper.WaitForExit(150000)) { throw 'the change never ended' }
    Start-Sleep 8
    $running = @(Get-Process video_app -ErrorAction SilentlyContinue)
    Get-ChildItem $env:APPDATA -Recurse -Filter log.txt | ForEach-Object { Get-Content $_.FullName | Write-Host }
    $running | Stop-Process -Force
    Start-Sleep 1
    $state = Get-Content "$updates/updates.json" -Raw
    Write-Host $state
    if ($running.Count -ne 1) { throw "$($running.Count) programs run after the change, not 1" }
    if ((Get-FileHash $program).Hash -ne (Get-FileHash $Built).Hash) { throw 'the wrong program is in place' }
    $state | ConvertFrom-Json
}

$good = Change $Built
if ($good.bad -or $good.history.Count -ne 1) { throw 'a version that works did not stay' }
$bad = Change "$env:SystemRoot/System32/where.exe"
# `went_back` is empty again: the old one is running, and has told him.
if ($bad.bad -notcontains 'c2') { throw 'a version that does not work was kept' }
Write-Host 'It opens, updates, and goes back.'
