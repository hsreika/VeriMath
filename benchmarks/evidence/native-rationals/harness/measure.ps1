# Serial measurements on Windows. Set up the locked builds and the probes first.
param(
    [Parameter(Mandatory)][string]$Python,
    [switch]$NoCache,
    [switch]$NoBlood,
    [string]$Candidate = 'engine',
    [string]$Prefix = 'final',
    [string[]]$Select = @('control', 'sample', 'full', 'memory', 'kernels', 'blood', 'workloads', 'compile', 'sustained')
)
$ErrorActionPreference = 'Stop'
$lab = $PSScriptRoot
$env:PYTHONUTF8 = '1'
$env:PYTHONDONTWRITEBYTECODE = '1'
$a = 'old'
$commands = [ordered]@{
    control = @('replay.py', 32, $a, $a)
    sample = @('replay.py', 81, $a, $Candidate)
    full = @('replay.py', 'full', 25, $a, $Candidate)
    memory = @('retained.py', 11, $a, $Candidate)
    kernels = @('micro.py', 35, $a, $Candidate)
    blood = @('micro.py', 35, $a, $Candidate, 'blood', 'raw')
    workloads = @('workloads.py', 45, $a, $Candidate)
    compile = @('compile.py', 7, $a, $Candidate)
    sustained = @('workloads.py', 17, $a, $Candidate, '--sustained')
}
if ($NoCache) { $Select = @($Select | Where-Object { $_ -notin 'control','sample','full' }) }
if ($NoBlood) { $Select = @($Select | Where-Object { $_ -ne 'blood' }) }
if ($Select | Where-Object { -not $commands.Contains($_) }) { throw "Unknown experiment" }
$trace = Join-Path $lab "measurements/$Prefix-trace"
New-Item -ItemType Directory -Path $trace -ErrorAction Stop | Out-Null
$monitor = Start-ThreadJob -ArgumentList $trace -ScriptBlock {
    param($trace)
    $counters = @('\Processor Information(0,4)\% Processor Performance',
        '\Processor Information(0,4)\Processor Frequency',
        '\Processor Information(0,4)\% Performance Limit',
        '\Processor Information(0,4)\Performance Limit Flags',
        '\Processor Information(_Total)\% Processor Time')
    $log = Join-Path $trace 'cpu.csv'
    $writer = [System.IO.StreamWriter]::new($log, $false)
    try {
        $writer.WriteLine('epoch_ms,performance_pct,reported_mhz,limit_pct,limit_flags,system_busy_pct')
        Get-Counter -Counter $counters -SampleInterval 2 -Continuous | ForEach-Object {
            $values = $_.CounterSamples | ForEach-Object { $_.CookedValue.ToString('0.0000',[cultureinfo]::InvariantCulture) }
            $writer.WriteLine(([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds(),($values -join ',') -join ','))
            $writer.Flush()
        }
    } finally { $writer.Dispose() }
}
try {
    $failure = @()
    foreach ($mode in $Select) {
        $params = $commands[$mode]
        $arguments = $params[1..($params.Count - 1)]
        $name = "$Prefix-$mode"
        $start = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
        Write-Output "START $name"
        & $Python -B -u "$lab/$($params[0])" $name @arguments *> "$trace/$mode.log"
        $code = $LASTEXITCODE
        $end = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
        [pscustomobject]@{name=$name; start_ms=$start; end_ms=$end; returncode=$code; args=$params} |
            ConvertTo-Json -Compress | Add-Content -Encoding utf8 "$trace/jobs.jsonl"
        if ($code) {
            $failure += $mode
            Get-Content "$trace/$mode.log" -Tail 15
        }
        Write-Output "DONE $name $code"
    }
} finally {
    Stop-Job -Job $monitor
    Receive-Job -Job $monitor
    Remove-Job -Job $monitor
}
if ($failure.Count) { throw "Failed measurements $failure" }
