# Puts the app on this PC, with shortcuts on the Start menu and the desktop. After that it updates itself: the button
# builds what has changed here (docs/decisions/0021-built-on-his-pc.md). Without git and Rust, or when it does not build,
# he gets the newest finished one, and the button fetches those. Can be run again at any time. Paste in PowerShell:
#   irm https://raw.githubusercontent.com/highresno/creator/experimental/setup.ps1 | iex
& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'
    $channel = 'experimental'
    $builds = "https://github.com/highresno/creator/releases/download/build-$channel"
    # The two are for .github/try_local.ps1 and the workflows, which try this.
    $from = if ($env:CREATE_FROM) { $env:CREATE_FROM } else { 'https://github.com/highresno/creator' }
    $builds_here = -not $env:CREATE_ONLY_FINISHED
    # The name he sees has one place, also here.
    $labels = irm "https://raw.githubusercontent.com/highresno/creator/$channel/crates/app_labels/src/labels.txt"
    $name = [regex]::Match($labels, '(?m)^app\.name = (.+?)\r?$').Groups[1].Value

    $folder = Join-Path $env:LOCALAPPDATA 'Programs\video_app'
    $program = Join-Path $folder 'video_app.exe'
    $new = Join-Path $folder 'setup.exe.part'
    if (Get-Process video_app -ErrorAction SilentlyContinue) { throw "Close $name and run this again." }
    New-Item -ItemType Directory -Force $folder | Out-Null

    $built = $null
    $missing = @('git', 'rustup' | Where-Object { -not (Get-Command $_ -ErrorAction SilentlyContinue) })
    if ($builds_here -and $missing) { Write-Host "Not here: $($missing -join ', '). $name is fetched finished instead." }
    if ($builds_here -and -not $missing) {
        $build = Join-Path $folder 'build'
        $source = Join-Path $build 'src'
        if (-not (Test-Path (Join-Path $source '.git'))) {
            git -c core.autocrlf=false clone --quiet --single-branch --branch $channel --config core.autocrlf=false $from $source
        }
        git -C $source fetch --quiet origin "+refs/heads/${channel}:refs/remotes/origin/$channel"
        git -C $source checkout --quiet --force --detach "origin/$channel"
        if ($LASTEXITCODE) { throw 'The project could not be fetched. Run this again.' }
        $env:APP_CHANNEL = $channel
        $env:APP_COMMIT = (git -C $source rev-parse HEAD).Trim()
        Write-Host "Building $name. The first time takes some minutes."
        powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $source 'xtask\local.ps1') -Folder $build |
            ForEach-Object { if ($_ -match '^ready: (.+)$') { $built = $Matches[1] } elseif ($_ -notmatch '^\{') { Write-Host $_ } }
        if ($LASTEXITCODE) { $built = $null }
        Remove-Item Env:APP_CHANNEL, Env:APP_COMMIT
        if (-not $built) { Write-Host "It could not be built. $name is fetched finished instead." }
    }
    if ($built) {
        Copy-Item $built $new -Force
    } else {
        $finished = (curl.exe -fsSL "$builds/build.json") -join "`n" | ConvertFrom-Json
        curl.exe -fL --progress-bar -o $new "$builds/$($finished.file)"
        if ((Get-FileHash $new -Algorithm SHA256).Hash -ne $finished.sha256) { throw 'The download is damaged. Run this again.' }
    }
    if (Get-Process video_app -ErrorAction SilentlyContinue) { throw "Close $name and run this again." }
    Move-Item -Force $new $program

    $shell = New-Object -ComObject WScript.Shell
    foreach ($place in 'Programs', 'Desktop') {
        $link = $shell.CreateShortcut((Join-Path ([Environment]::GetFolderPath($place)) "$name.lnk"))
        $link.TargetPath = $program
        $link.WorkingDirectory = $folder
        $link.Save()
    }
    Start-Process $program
    Write-Host "$name is ready. Start it from the desktop or the Start menu from now on."
}
