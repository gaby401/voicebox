param([int]$Runs = 5, [string]$Output = "benchmark-results", [string]$BaseUrl = "http://127.0.0.1:17481")
$ErrorActionPreference = 'Stop'
if ($Runs -lt 2) { throw "At least two runs required" }
New-Item -ItemType Directory -Force $Output | Out-Null
$health = Invoke-RestMethod "$BaseUrl/health"
if (-not $health.engine_configured) { throw "Piper not configured" }
$cases = [ordered]@{
  short = "Hello. This is a local speech test."
  punctuation = "Dr. Smith arrived at 3:45 p.m. Is everything ready? Yes!"
  long = ("The sun rises above the ocean. A gentle breeze moves through the trees. " * 12)
}
function Read-Wav([string]$Path) {
  $b = [IO.File]::ReadAllBytes((Resolve-Path $Path).Path)
  if ($b.Length -lt 44 -or [Text.Encoding]::ASCII.GetString($b,0,4) -ne 'RIFF' -or [Text.Encoding]::ASCII.GetString($b,8,4) -ne 'WAVE') { throw "Invalid WAV" }
  $rate = 0; $align = 0; $data = 0; $byteRate = 0; $channels = 0; $bits = 0
  for ($i=12; $i+8 -le $b.Length;) {
    $id = [Text.Encoding]::ASCII.GetString($b,$i,4)
    $n = [long][BitConverter]::ToUInt32($b,$i+4)
    $p = $i+8
    if ($p+$n -gt $b.Length) { throw "Truncated WAV chunk" }
    if ($id -eq 'fmt ' -and $n -ge 16) {
      if ([BitConverter]::ToUInt16($b,$p) -ne 1) { throw "Expected PCM WAV" }
      $channels = [BitConverter]::ToUInt16($b,$p+2)
      $rate = [BitConverter]::ToUInt32($b,$p+4)
      $byteRate = [BitConverter]::ToUInt32($b,$p+8)
      $align = [BitConverter]::ToUInt16($b,$p+12)
      $bits = [BitConverter]::ToUInt16($b,$p+14)
    }
    if ($id -eq 'data') { $data += $n }
    $i = $p+$n+($n % 2)
  }
  if (!$rate -or !$align -or !$channels -or !$bits -or !$data -or ($data % $align) -or ($byteRate -ne $rate*$align) -or ($align -ne $channels*$bits/8)) { throw "Invalid PCM metadata" }
  @{ seconds = $data / ($rate*$align); sample_rate = $rate; channels = $channels; bits = $bits }
}
$rows = foreach ($name in $cases.Keys) {
  for ($r=1; $r -le $Runs; $r++) {
    $body = @{model='piper';voice='default';input=$cases[$name];response_format='wav'} | ConvertTo-Json -Compress
    $file = Join-Path $Output "$name-$r.wav"
    $sw = [Diagnostics.Stopwatch]::StartNew()
    Invoke-WebRequest -UseBasicParsing -Uri "$BaseUrl/v1/audio/speech" -Method Post -ContentType 'application/json' -Body $body -OutFile $file
    $sw.Stop()
    $wav = Read-Wav $file
    [pscustomobject]@{case=$name;run=$r;latency_ms=$sw.Elapsed.TotalMilliseconds;audio_seconds=$wav.seconds;sample_rate=$wav.sample_rate;channels=$wav.channels;bits=$wav.bits;rtf=$sw.Elapsed.TotalSeconds/$wav.seconds}
  }
}
$rows | Export-Csv (Join-Path $Output 'samples.csv') -NoTypeInformation
$summary = foreach ($group in ($rows | Group-Object case)) {
  $sorted = @($group.Group.latency_ms | Sort-Object)
  $mid = [int][Math]::Floor($sorted.Count/2)
  $median = if ($sorted.Count % 2) {$sorted[$mid]} else {($sorted[$mid-1]+$sorted[$mid])/2}
  [pscustomobject]@{case=$group.Name;median_ms=$median;p95_ms=$sorted[[int]([Math]::Ceiling(.95*$sorted.Count)-1)];mean_rtf=($group.Group.rtf | Measure-Object -Average).Average}
}
$summary | Export-Csv (Join-Path $Output 'summary.csv') -NoTypeInformation
$health | ConvertTo-Json | Set-Content (Join-Path $Output 'health.json')
$summary | Format-Table
