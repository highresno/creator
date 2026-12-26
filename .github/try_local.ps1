# Tries on a real Windows, from the start to the end, what happens on his PC: setup.ps1 puts the app there, changes are
# pushed, the app finds them, builds them and changes places with the new one. One that does not build leaves the app as it
# is, and one that does not come up gives the old one and his work back. Nothing here touches the real project: what is
# pushed goes to a copy of it on this machine.
$ErrorActionPreference = 'Stop'
$pushed = Join-Path $env:RUNNER_TEMP 'pushed'
$app = Join-Path $env:LOCALAPPDATA 'Programs\video_app'
$data = Join-Path $env:APPDATA 'video_app_experimental'
$last = Join-Path $data 'last.create'

git clone --quiet . $pushed
git -C $pushed checkout --quiet -B experimental
git -C $pushed config user.name try
git -C $pushed config user.email try@example.com
# Pushing = a commit there.
function Push($words, $file, $from, $to) {
    $path = Join-Path $pushed $file
    $text = [IO.File]::ReadAllText($path)
    if (-not $text.Contains($from)) { throw "$file has no: $from" }
    [IO.File]::WriteAllText($path, $text.Replace($from, $to))
    git -C $pushed commit --quiet --all -m $words
    if ($LASTEXITCODE) { throw 'no commit' }
    (git -C $pushed rev-parse HEAD).Trim()
}
function State { try { Get-Content "$app\updates\updates.json" -Raw | ConvertFrom-Json } catch { $null } }
function Until($what, $minutes, $there) {
    $began = Get-Date
    while (-not (& $there)) {
        if (((Get-Date) - $began).TotalMinutes -gt $minutes) {
            Write-Host (State | ConvertTo-Json -Depth 5)
            Get-Content "$app\build\log.txt" -Tail 40 -ErrorAction SilentlyContinue | Write-Host
            Get-Content "$data\log.txt" -Tail 40 -ErrorAction SilentlyContinue | Write-Host
            throw "not in $minutes minutes: $what"
        }
        Start-Sleep 1
    }
    Write-Host "$what, after $([int]((Get-Date) - $began).TotalSeconds) seconds"
}
function One-Runs { @(Get-Process video_app -ErrorAction SilentlyContinue).Count -eq 1 }

# What he made in a quick build. The work is made by the app itself, further down.
$env:CREATE_FROM = $pushed
$began = Get-Date
Get-Content -Raw "$pushed\setup.ps1" | Invoke-Expression
Write-Host "setup.ps1 took $([int]((Get-Date) - $began).TotalSeconds) seconds"
if (-not (Test-Path "$app\build\src\.git")) { throw 'the project is not beside the app' }
Until 'the app is open' 1 { (One-Runs) -and (Test-Path "$app\updates\is_up") }
$log = Get-Content "$app\updates\updates.json" -Raw

# From here it updates by itself, as when he has turned that on: nobody can press here.
Get-Process video_app | ForEach-Object { $null = $_.CloseMainWindow() }
Until 'it is closed, with his work written down' 1 { -not (Get-Process video_app -ErrorAction SilentlyContinue) -and (Test-Path $last) }
$state = State
$state.automatic = $true
[IO.File]::WriteAllText("$app\updates\updates.json", ($state | ConvertTo-Json -Depth 5))
$quick = "${data}_quick".Replace('video_app_experimental_quick', 'video_app_quick_try')
New-Item -ItemType Directory -Force "$quick\projects" | Out-Null
Copy-Item "$pushed\crates\app_format\tests\files\$((Get-ChildItem "$pushed\crates\app_format\tests\files" -Filter *.create | Select-Object -Last 1).Name)" "$quick\projects\mine.create"
Start-Process "$app\video_app.exe"
Until 'the work from the quick build is there' 1 { Test-Path "$data\projects\mine.create" }

$good = Push 'Another word' 'crates/app_labels/src/labels.txt' 'updates.dismiss = Dismiss' 'updates.dismiss = Away'
Until 'a change that was pushed is in place' 12 { (State).history.commit -contains $good }
Until 'one app is open' 1 { One-Runs }

$bad = Push 'It does not build' 'crates/video_app/src/main.rs' 'fn main() -> eframe::Result {' 'fn main() -> eframe::Result { nonsense'
Until 'it says why it does not build' 12 { (Get-Content "$app\build\log.txt" -Raw -ErrorAction SilentlyContinue) -match 'could not compile' }
Start-Sleep 5
if (-not (One-Runs) -or (State).history[0].commit -ne $good) { throw 'the app is not as it was' }

# This one writes in his work and falls over.
$falls = 'std::fs::write(app_format::data_home().unwrap_or_default().join("video_app_experimental/last.create"), "spoilt").ok(); std::process::exit(3);'
$crash = Push 'It falls over' 'crates/video_app/src/main.rs' 'fn main() -> eframe::Result { nonsense' 'fn main() -> eframe::Result { if !app_update::finish() { FALLS }'.Replace('FALLS', $falls)
Until 'one that falls over is gone again' 12 { (State).bad -contains $crash }
Until 'the old one is open' 1 { One-Runs }
Start-Sleep 5
if ((Get-Content $last -Raw) -match 'spoilt') { throw 'his work did not come back' }
if (-not (Get-ChildItem "$app\updates\before" -Recurse -Filter '*last.create' | Where-Object FullName -match 'after' | Select-String 'spoilt')) { throw 'what the new one wrote is not kept' }

$mended = Push 'It works again' 'crates/video_app/src/main.rs' "if !app_update::finish() { $falls }" ''
Until 'the one after it is in place' 12 { (State).history.commit -contains $mended }
Until 'one app is open' 1 { One-Runs }
Get-Process video_app | Stop-Process
Write-Host (State | ConvertTo-Json -Depth 5)
Write-Host 'Set up, updated, could not be built, fell over, went back, and went on.'
