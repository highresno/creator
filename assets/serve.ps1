# Serves this folder on http://localhost:8766 (WebGL can't load pictures from file://). Close the window to stop.
$root = $PSScriptRoot; $port = 8766; $url = "http://localhost:$port/"
$l = New-Object System.Net.HttpListener; $l.Prefixes.Add($url)
try { $l.Start() } catch {
  # Port taken: normally this server in another window, so just open the page. Otherwise keep the error readable.
  try { [void](Invoke-WebRequest $url -UseBasicParsing -TimeoutSec 5); Start-Process $url; exit 0 } catch {}
  Write-Host "Could not start on ${url}: $($_.Exception.Message)" -ForegroundColor Red
  Write-Host 'Close any other Create server window and try again.'; [void](Read-Host 'Press Enter to close'); exit 1
}
# Each request runs on its own thread: a paused video stops reading its answer, and on one thread that blocked the whole server.
$handle = {
  param($c, $root)
  $types = @{'.html'='text/html; charset=utf-8';'.css'='text/css';'.js'='text/javascript';'.jpg'='image/jpeg';'.png'='image/png';'.webp'='image/webp';'.svg'='image/svg+xml';'.json'='application/json';'.mp4'='video/mp4';'.webm'='video/webm';'.mov'='video/quicktime';'.wav'='audio/wav';'.mp3'='audio/mpeg'}
  $q = $c.Response; $fs = $null
  try {
    $p = [Uri]::UnescapeDataString($c.Request.Url.AbsolutePath.TrimStart('/')); if ($p -eq '') { $p = 'index.html' }
    $f = [IO.Path]::GetFullPath([IO.Path]::Combine($root, $p))
    if (-not ($f.StartsWith($root + '\') -and [IO.File]::Exists($f))) { $q.StatusCode = 404; return }
    $fs = New-Object IO.FileStream($f, 'Open', 'Read', 'ReadWrite'); $len = $fs.Length
    $t = $types[[IO.Path]::GetExtension($f).ToLower()]; $q.ContentType = $(if ($t) { $t } else { 'application/octet-stream' })
    $q.Headers.Add('Cache-Control','no-store'); $q.Headers.Add('Accept-Ranges','bytes')
    [int64]$s = 0; [int64]$end = $len - 1
    if ($c.Request.Headers['Range'] -match '^bytes=(\d*)-(\d*)$' -and ($matches[1] + $matches[2]) -ne '') { # video seeking needs byte ranges
      if ($matches[1] -ne '') { $s = [int64]$matches[1]; if ($matches[2] -ne '') { $end = [Math]::Min([int64]$matches[2], $len - 1) } }
      else { $s = [Math]::Max([int64]0, $len - [int64]$matches[2]) }
      if ($s -gt $end) { $q.StatusCode = 416; $q.Headers.Add('Content-Range', "bytes */$len"); return }
      $end = [Math]::Min($end, $s + 2097151) # at most 2 MB per answer
      $q.StatusCode = 206; $q.Headers.Add('Content-Range', "bytes $s-$end/$len")
    }
    $left = $end - $s + 1; $q.ContentLength64 = $left; [void]$fs.Seek($s, 'Begin'); $b = New-Object byte[] 65536
    while ($left -gt 0) { $n = $fs.Read($b, 0, [int][Math]::Min($left, $b.Length)); if ($n -le 0) { break }; $q.OutputStream.Write($b, 0, $n); $left -= $n }
  } catch {} # the browser may hang up mid-file
  finally { if ($fs) { $fs.Dispose() }; try { $q.Close() } catch { $q.Abort() } }
}
$pool = [RunspaceFactory]::CreateRunspacePool(1, 32); $pool.Open(); $jobs = New-Object Collections.ArrayList
Start-Process $url
Write-Host "Create prototype on $url  (close this window to stop)"
while ($l.IsListening) {
  $c = $l.GetContext()
  foreach ($j in @($jobs)) { if ($j.Run.IsCompleted) { $j.Shell.Dispose(); $jobs.Remove($j) } }
  $w = [PowerShell]::Create(); $w.RunspacePool = $pool; [void]$w.AddScript($handle).AddArgument($c).AddArgument($root)
  [void]$jobs.Add([pscustomobject]@{ Shell = $w; Run = $w.BeginInvoke() })
}