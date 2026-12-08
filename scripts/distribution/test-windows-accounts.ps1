# Run on a disposable hosted Windows runner. The peer runs as built-in Local Service.
param([Parameter(Mandatory)][string]$TestBinary)
$ErrorActionPreference = 'Stop'
$tag = 'fg-ownership-' + [guid]::NewGuid().ToString('N')
$base = Join-Path $env:ProgramData $tag
$task = $null
$owner = $null
try {
    foreach ($dir in @($base, "$base/owner", "$base/readonly", "$base/result")) {
        New-Item -ItemType Directory -Path $dir | Out-Null
    }
    Copy-Item $TestBinary "$base/tests.exe"
    # S-1-5-19 is Local Service. Remove inherited writable grants on the private test tree.
    icacls $base /inheritance:r /grant:r '*S-1-5-32-544:(OI)(CI)F' '*S-1-5-18:(OI)(CI)F' '*S-1-5-19:(OI)(CI)RX' | Out-Null
    if ($LASTEXITCODE) { throw 'could not establish test ACL' }
    icacls "$base/result" /grant:r '*S-1-5-19:(OI)(CI)M' | Out-Null
    if ($LASTEXITCODE) { throw 'could not grant write access to the result directory' }
    $env:FG_WIN_GRANT_TEST_DIR = "$base/owner"
    $owner = Start-Process "$base/tests.exe" -ArgumentList '--exact','holder','--nocapture' -RedirectStandardOutput "$base/ready" -PassThru
    Remove-Item Env:FG_WIN_GRANT_TEST_DIR
    for ($i = 0; $i -lt 100; $i++) {
        if (Select-String -Path "$base/ready" -Pattern 'GRANT_READY' -Quiet) { break }
        Start-Sleep -Milliseconds 100
    }
    if ($owner.HasExited -or !(Select-String -Path "$base/ready" -Pattern 'GRANT_READY' -Quiet)) { throw 'owner failed to start' }
    $peerScript = @'
$ErrorActionPreference = 'Stop'
$env:FG_GRANT_ACCOUNT_ROOT = $PSScriptRoot
if (Test-Path "$PSScriptRoot/free") { $env:FG_GRANT_EXPECT_FREE='1' }
& "$PSScriptRoot/tests.exe" --exact account_peer --nocapture *> "$PSScriptRoot/result/peer.log"
exit $LASTEXITCODE
'@
    Set-Content "$base/peer.ps1" $peerScript
    $action = New-ScheduledTaskAction -Execute "$env:SystemRoot/System32/WindowsPowerShell/v1.0/powershell.exe" -Argument "-NoProfile -NonInteractive -ExecutionPolicy RemoteSigned -File `"$base/peer.ps1`""
    $principal = New-ScheduledTaskPrincipal -UserId 'S-1-5-19' -LogonType ServiceAccount
    $task = Register-ScheduledTask -TaskName $tag -Action $action -Principal $principal
    foreach ($mode in @('held','released')) {
        if ($mode -eq 'released') {
            $owner.Kill()
            $owner.WaitForExit()
            New-Item -ItemType File -Path "$base/free" | Out-Null
        }
        Start-ScheduledTask -TaskName $tag
        for ($i = 0; $i -lt 150; $i++) {
            if ((Test-Path "$base/result/peer.log") -and (Get-ScheduledTask -TaskName $tag).State -ne 'Running') { break }
            Start-Sleep -Milliseconds 100
        }
        Get-Content "$base/result/peer.log"
        if ((Get-ScheduledTaskInfo -TaskName $tag).LastTaskResult -ne 0 -or
            !(Select-String -Path "$base/result/peer.log" -Pattern '1 passed; 0 failed' -Quiet)) {
            throw "cross-account ownership check failed ($mode)"
        }
        Remove-Item "$base/result/peer.log"
    }
} finally {
    if ($owner -and !$owner.HasExited) { $owner.Kill(); $owner.WaitForExit() }
    if ($task) { Unregister-ScheduledTask -TaskName $tag -Confirm:$false }
    if (Test-Path $base) { Remove-Item -Recurse -Force $base }
}
