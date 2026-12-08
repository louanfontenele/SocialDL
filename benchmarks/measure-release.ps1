param(
    [string]$BinaryPath = "target\release\socialdl.exe",
    [int]$TestPort = 19847
)

$ErrorActionPreference = "Stop"

if (-not (Test-Path $BinaryPath)) {
    throw "Release binary not found at $BinaryPath. Run `cargo build --release -p socialdl-cli` first."
}

$FileInfo = Get-Item $BinaryPath
$SizeMB = [math]::Round($FileInfo.Length / 1MB, 2)

$Sw = [System.Diagnostics.Stopwatch]::StartNew()
& $BinaryPath version | Out-Null
$Sw.Stop()
$ColdVersionMs = $Sw.ElapsedMilliseconds

$Proc = Start-Process -FilePath $BinaryPath -ArgumentList "serve", "--port", "$TestPort", "--quiet" -PassThru -WindowStyle Hidden
Start-Sleep -Seconds 2

try {
    $Proc.Refresh()
    $WorkingSetMB = [math]::Round($Proc.WorkingSet64 / 1MB, 2)
    $PrivateMB = [math]::Round($Proc.PrivateMemorySize64 / 1MB, 2)

    $ApiSw = [System.Diagnostics.Stopwatch]::StartNew()
    $Health = Invoke-RestMethod -Uri "http://127.0.0.1:$TestPort/api/v1/health" -TimeoutSec 2
    $ApiSw.Stop()

    [PSCustomObject]@{
        BinarySizeBytes  = $FileInfo.Length
        BinarySizeMB     = $SizeMB
        CliColdStartMs   = $ColdVersionMs
        IdleWorkingSetMB = $WorkingSetMB
        IdlePrivateMemMB = $PrivateMB
        HealthLatencyMs  = $ApiSw.ElapsedMilliseconds
        HealthStatus     = $Health.status
    } | ConvertTo-Json
}
finally {
    if (-not $Proc.HasExited) {
        Stop-Process -Id $Proc.Id -Force -ErrorAction SilentlyContinue
    }
}
