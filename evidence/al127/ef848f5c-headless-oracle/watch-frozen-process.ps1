param(
  [Parameter(Mandatory=$true)][string]$OutPath
)
$deadline = (Get-Date).AddMinutes(90)
$seen = $false
$processName = ""
$samples = 0
$maxWorkingSet = [int64]0
$maxPagedMemory = [int64]0
$maxCpuSeconds = [double]0
while ((Get-Date) -lt $deadline) {
  $proc = Get-Process -ErrorAction SilentlyContinue |
    Where-Object { $_.ProcessName -like 'frozen_pipeline*' } |
    Sort-Object WorkingSet64 -Descending |
    Select-Object -First 1
  if ($proc) {
    $seen = $true
    $processName = $proc.ProcessName
    $samples += 1
    if ($proc.WorkingSet64 -gt $maxWorkingSet) { $maxWorkingSet = [int64]$proc.WorkingSet64 }
    if ($proc.PagedMemorySize64 -gt $maxPagedMemory) { $maxPagedMemory = [int64]$proc.PagedMemorySize64 }
    if ($proc.TotalProcessorTime.TotalSeconds -gt $maxCpuSeconds) { $maxCpuSeconds = [double]$proc.TotalProcessorTime.TotalSeconds }
  } elseif ($seen) {
    break
  }
  Start-Sleep -Milliseconds 500
}
$result = [pscustomobject]@{
  seen = $seen
  process_name = $processName
  samples = $samples
  max_working_set_bytes = $maxWorkingSet
  max_paged_memory_bytes = $maxPagedMemory
  max_total_processor_seconds = [math]::Round($maxCpuSeconds, 3)
  observed_at_utc = (Get-Date).ToUniversalTime().ToString('o')
}
$result | ConvertTo-Json | Set-Content -Encoding UTF8 $OutPath
