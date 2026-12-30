<#
Đo CPU và RAM của một tiến trình trong N giây.
Dùng: pwsh scripts/measure.ps1 -Name petit-tracker -Seconds 30
In: CPU trung bình (% của một lõi logic chia cho số lõi), RAM working set và private (MB) trung bình và lớn nhất.
Cộng cả tiến trình con (msedgewebview2) nếu có.
#>
param(
  [Parameter(Mandatory)] [string] $Name,
  [int] $Seconds = 30,
  [int] $IntervalMs = 1000
)

$cores = [Environment]::ProcessorCount
function Get-Tree($rootName) {
  $roots = Get-Process -Name $rootName -ErrorAction SilentlyContinue
  if (-not $roots) { return @() }
  $ids = [System.Collections.Generic.HashSet[int]]::new()
  foreach ($r in $roots) { [void]$ids.Add($r.Id) }
  $all = Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId
  do {
    $added = $false
    foreach ($p in $all) {
      if ($ids.Contains([int]$p.ParentProcessId) -and $ids.Add([int]$p.ProcessId)) { $added = $true }
    }
  } while ($added)
  $ids | ForEach-Object { Get-Process -Id $_ -ErrorAction SilentlyContinue }
}

$samples = @()
$prev = $null
$end = (Get-Date).AddSeconds($Seconds)
while ((Get-Date) -lt $end) {
  $procs = @(Get-Tree $Name)
  if ($procs.Count -eq 0) { Write-Error "Không thấy tiến trình '$Name'"; exit 1 }
  $cpuSec = ($procs | ForEach-Object { $_.TotalProcessorTime.TotalSeconds } | Measure-Object -Sum).Sum
  $now = Get-Date
  $ws = ($procs | Measure-Object -Property WorkingSet64 -Sum).Sum / 1MB
  $pv = ($procs | Measure-Object -Property PrivateMemorySize64 -Sum).Sum / 1MB
  if ($prev) {
    $dt = ($now - $prev.t).TotalSeconds
    $pct = 100 * ($cpuSec - $prev.cpu) / $dt / $cores
    $samples += [pscustomobject]@{ cpu = $pct; ws = $ws; pv = $pv }
  }
  $prev = @{ t = $now; cpu = $cpuSec }
  Start-Sleep -Milliseconds $IntervalMs
}

$avg = { param($p) [math]::Round(($samples | Measure-Object -Property $p -Average).Average, 2) }
$max = { param($p) [math]::Round(($samples | Measure-Object -Property $p -Maximum).Maximum, 2) }
[pscustomobject]@{
  Process     = $Name
  Samples     = $samples.Count
  Cores       = $cores
  CpuAvgPct   = & $avg 'cpu'
  CpuMaxPct   = & $max 'cpu'
  WorkingSetAvgMB = & $avg 'ws'
  WorkingSetMaxMB = & $max 'ws'
  PrivateAvgMB    = & $avg 'pv'
  PrivateMaxMB    = & $max 'pv'
} | Format-List
