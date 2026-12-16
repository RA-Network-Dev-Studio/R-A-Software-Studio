Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class StudioJob {
 [StructLayout(LayoutKind.Sequential)]
 public struct Totals {public long User, Kernel, PeriodUser, PeriodKernel; public uint Faults, Total, Active, Terminated;}
 [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
 public static extern IntPtr CreateJobObject(IntPtr security,string name);
 [DllImport("kernel32.dll",SetLastError=true)]
 public static extern bool AssignProcessToJobObject(IntPtr job, IntPtr process);
 [DllImport("kernel32.dll",SetLastError=true)]
 static extern bool QueryInformationJobObject(IntPtr job,int kind, out Totals totals,int length,IntPtr returned);
 [DllImport("kernel32.dll")]public static extern bool CloseHandle(IntPtr handle);
 public static uint Count(IntPtr job){
 Totals stats;
 if(!QueryInformationJobObject(job,1,out stats,Marshal.SizeOf(typeof(Totals)),IntPtr.Zero))throw new System.ComponentModel.Win32Exception();
 return stats.Total;
 }
}
'@
$ErrorActionPreference = 'Stop'
$variables = @('RA_NEW_QA_PROFILE','RA_STUDIO_DATA_DIR','RA_CORE_ADDR','ENGINE_PORT','TAILSCALE_BIN')
$previous = @{}
foreach ($name in $variables) { $previous[$name] = [Environment]::GetEnvironmentVariable($name) }
Push-Location (Split-Path -Parent $PSScriptRoot)
$job = [IntPtr]::Zero
try {
    $bench = Join-Path $env:TEMP ('RAStudio-Native-' + [guid]::NewGuid().ToString('N'))
    $env:RA_NEW_QA_PROFILE = $bench
    cargo test --locked initialize_isolated_measurement_profile --quiet
    if ($LASTEXITCODE) { throw 'Profile creation failed' }
    Write-Output $bench
    $env:RA_STUDIO_DATA_DIR = $bench
    $env:RA_CORE_ADDR = '127.0.0.1:0'
    $env:ENGINE_PORT = '0'
    [Environment]::SetEnvironmentVariable('TAILSCALE_BIN',$null)
    $exe = (Resolve-Path target/release/ra-studio.exe).Path
    $job = [StudioJob]::CreateJobObject([intptr]::Zero,$null)
    # Warm up the Windows counter provider before the first timed interval.
    Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter "IDProcess=$PID" | Out-Null
    $proc = Start-Process -FilePath $exe -ArgumentList '--measure' -PassThru -RedirectStandardError "$bench/std.err" -RedirectStandardOutput "$bench/std.out"
    $clock = [Diagnostics.Stopwatch]::StartNew()
    if (![StudioJob]::AssignProcessToJobObject($job,$proc.Handle)) { throw 'Job accounting unavailable' }
    $samples = @()
    while (!$proc.HasExited -and $clock.Elapsed.TotalSeconds -lt 45) {
        $t = $clock.Elapsed.TotalSeconds
        if (($t -gt 3 -and $t -lt 11) -or ($t -gt 21.6 -and $t -lt 28.8)) {
            $proc.Refresh()
            $priv = (Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter "IDProcess=$($proc.Id)" | Select-Object -First 1).WorkingSetPrivate
            if ($priv) {
                $samples += [pscustomobject]@{
                    Phase = if ($t -lt 12) {'Board'} else {'Voice'}
                    At = $t
                    WS = $proc.WorkingSet64 / 1MB
                    PrivateWS = $priv / 1MB
                    CPU = $proc.TotalProcessorTime.TotalMilliseconds
                }
            }
        }
        Start-Sleep -Milliseconds 240
    }
    if (!$proc.HasExited -or $proc.ExitCode -ne 0) { throw 'Measurement failed' }
    $total = [StudioJob]::Count($job)
    Write-Output "Windows job total=$total"
    $samples | ConvertTo-Json | Set-Content "$bench/samples.json"
    $samples | Group-Object Phase | ForEach-Object {
        $d = $_.Group
        if ($d.Count -lt 2) { throw 'Insufficient samples' }
        [pscustomobject]@{
            Phase = $_.Name
            Samples = $d.Count
            WS = ($d.WS | Measure-Object -Average).Average
            PeakPrivateWS = ($d.PrivateWS | Measure-Object -Maximum).Maximum
            PrivateWS = ($d.PrivateWS | Measure-Object -Average).Average
            PeakWS = ($d.WS | Measure-Object -Maximum).Maximum
            CPU = ($d[-1].CPU-$d[0].CPU)/(10*($d[-1].At-$d[0].At)*[Environment]::ProcessorCount)
        }
    } | ConvertTo-Json
    Get-Content "$bench/std.err","$bench/media.json","$bench/frames.json","$bench/scroll.json" -Tail 4
    if ($total -ne 1) { throw 'Unexpected child process' }
    if (!(Get-Content "$bench/media.json" -Raw | ConvertFrom-Json).media_page) { throw 'Voice page not measured' }
    if (($samples.Phase | Sort-Object -Unique).Count -ne 2) { throw 'Measurement incomplete' }
} finally {
    if ($job -ne [IntPtr]::Zero) { [StudioJob]::CloseHandle($job) | Out-Null }
    foreach ($name in $variables) { [Environment]::SetEnvironmentVariable($name,$previous[$name]) }
    Pop-Location
}
