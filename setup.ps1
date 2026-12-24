# Puts the app on this PC, with shortcuts on the Start menu and the desktop. After that it updates itself.
# Paste in PowerShell:
#   irm https://raw.githubusercontent.com/highresno/creator/experimental/setup.ps1 | iex
& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'
    $channel = 'experimental'
    $builds = "https://github.com/highresno/creator/releases/download/build-$channel"
    # The name he sees has one place, also here.
    $labels = irm "https://raw.githubusercontent.com/highresno/creator/$channel/crates/app_labels/src/labels.txt"
    $name = [regex]::Match($labels, '(?m)^app\.name = (.+?)\r?$').Groups[1].Value

    $build = (curl.exe -fsSL "$builds/build.json") -join "`n" | ConvertFrom-Json
    $folder = Join-Path $env:LOCALAPPDATA 'Programs\video_app'
    $program = Join-Path $folder 'video_app.exe'
    $new = Join-Path $folder 'setup.exe.part'
    New-Item -ItemType Directory -Force $folder | Out-Null
    curl.exe -fL --progress-bar -o $new "$builds/$($build.file)"
    if ((Get-FileHash $new -Algorithm SHA256).Hash -ne $build.sha256) { throw 'The download is damaged. Run this again.' }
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
}
