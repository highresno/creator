# Serves this folder on http://localhost:8766 (WebGL can't load pictures from file://). Close the window to stop.
$root = $PSScriptRoot; $port = 8766
$l = New-Object System.Net.HttpListener; $l.Prefixes.Add("http://localhost:$port/"); $l.Start()
Start-Process "http://localhost:$port/"
$types = @{'.html'='text/html; charset=utf-8';'.css'='text/css';'.js'='text/javascript';'.jpg'='image/jpeg';'.png'='image/png';'.webp'='image/webp';'.svg'='image/svg+xml';'.json'='application/json';'.mp4'='video/mp4';'.webm'='video/webm';'.mov'='video/quicktime';'.wav'='audio/wav';'.mp3'='audio/mpeg'}
Write-Host "Create prototype on http://localhost:$port/  (close this window to stop)"
while ($l.IsListening) {
  $c = $l.GetContext(); $p = [Uri]::UnescapeDataString($c.Request.Url.AbsolutePath.TrimStart('/')); if ($p -eq '') { $p = 'index.html' }
  $f = [IO.Path]::GetFullPath((Join-Path $root $p))
  if ($f.StartsWith($root) -and (Test-Path $f -PathType Leaf)) {
    $b = [IO.File]::ReadAllBytes($f); $e = [IO.Path]::GetExtension($f).ToLower()
    $c.Response.ContentType = $(if ($types[$e]) { $types[$e] } else { 'application/octet-stream' })
    $c.Response.Headers.Add('Cache-Control','no-store'); $c.Response.Headers.Add('Accept-Ranges','bytes')
    $r = $c.Request.Headers['Range']; $s = 0; $n = $b.Length
    if ($r -match '^bytes=(\d*)-(\d*)$') { # video seeking needs byte ranges
      if ($matches[1] -ne '') { $s = [int64]$matches[1]; $end = $(if ($matches[2] -ne '') { [Math]::Min([int64]$matches[2], $b.Length - 1) } else { $b.Length - 1 }) }
      else { $s = [Math]::Max(0, $b.Length - [int64]$matches[2]); $end = $b.Length - 1 }
      $end = [Math]::Min($end, $s + 2097151) # at most 2 MB per answer: one big write blocked every other request (the page hung while the video seeked)
      $n = $end - $s + 1; $c.Response.StatusCode = 206; $c.Response.Headers.Add('Content-Range', "bytes $s-$end/$($b.Length)")
    }
    $c.Response.ContentLength64 = $n
    try { $c.Response.OutputStream.Write($b, $s, $n) } catch {} # the browser may hang up mid-file
  } else { $c.Response.StatusCode = 404 }
  try { $c.Response.Close() } catch {}
}
