# Serves this folder on http://localhost:8766 (WebGL can't load pictures from file://). Close the window to stop.
$root = $PSScriptRoot; $port = 8766
$l = New-Object System.Net.HttpListener; $l.Prefixes.Add("http://localhost:$port/"); $l.Start()
Start-Process "http://localhost:$port/"
$types = @{'.html'='text/html; charset=utf-8';'.css'='text/css';'.js'='text/javascript';'.jpg'='image/jpeg';'.png'='image/png';'.webp'='image/webp';'.svg'='image/svg+xml';'.json'='application/json'}
Write-Host "Create prototype on http://localhost:$port/  (close this window to stop)"
while ($l.IsListening) {
  $c = $l.GetContext(); $p = [Uri]::UnescapeDataString($c.Request.Url.AbsolutePath.TrimStart('/')); if ($p -eq '') { $p = 'index.html' }
  $f = [IO.Path]::GetFullPath((Join-Path $root $p))
  if ($f.StartsWith($root) -and (Test-Path $f -PathType Leaf)) {
    $b = [IO.File]::ReadAllBytes($f); $e = [IO.Path]::GetExtension($f).ToLower()
    $c.Response.ContentType = $(if ($types[$e]) { $types[$e] } else { 'application/octet-stream' })
    $c.Response.Headers.Add('Cache-Control','no-store'); $c.Response.OutputStream.Write($b, 0, $b.Length)
  } else { $c.Response.StatusCode = 404 }
  $c.Response.Close()
}
