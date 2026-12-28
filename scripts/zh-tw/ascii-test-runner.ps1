param([string]$TestExe, [Parameter(ValueFromRemainingArguments = $true)][string[]]$TestArgs)
$ErrorActionPreference = 'Stop'
# Upstream CASC's test creates an ASCII alias underneath its working directory.
# The source can live in a Unicode archive; run its tests from the ASCII archive root.
$working = if ($env:D2RHUB_ASCII_TEST_CWD) { $env:D2RHUB_ASCII_TEST_CWD } else { [IO.Path]::GetPathRoot((Get-Location).Path) }
if ($working -match '[^\x00-\x7f]') { throw 'The Rust test working directory must be ASCII.' }
Push-Location -LiteralPath $working
try { & $TestExe @TestArgs; $result = $LASTEXITCODE } finally { Pop-Location }
exit $result
