<#
Test and package the Taiwan edition from the current commit.

  powershell -NoProfile -ExecutionPolicy Bypass -File scripts\zh-tw\build.ps1 -ArchiveRoot <new folder>

Versions come from tauri.conf.json and buildInfo.json; nothing here needs editing for a new release.
-SkipTests packages only, after the same commit has already passed the tests separately.
#>
param(
    [Parameter(Mandatory = $true)][string]$ArchiveRoot,
    [string]$ProcessorRepo = '',
    [string]$PythonExe = 'python',
    [switch]$SkipTests
)
$ErrorActionPreference = 'Stop'
$source = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
$info = Get-Content -LiteralPath (Join-Path $source 'src/localization/buildInfo.json') -Raw -Encoding UTF8 | ConvertFrom-Json
$version = (Get-Content -LiteralPath (Join-Path $source 'src-tauri/tauri.conf.json') -Raw -Encoding UTF8 | ConvertFrom-Json).version
if ($version -ne $info.upstreamVersion) { throw "buildInfo.json records $($info.upstreamVersion), but the app version is $version." }
if (-not $ProcessorRepo) { $ProcessorRepo = Join-Path $source '../processor' }
$ProcessorRepo = (Resolve-Path -LiteralPath $ProcessorRepo).Path
$ArchiveRoot = [IO.Path]::GetFullPath($ArchiveRoot)
if ($ArchiveRoot.StartsWith($source, [StringComparison]::OrdinalIgnoreCase)) { throw 'Keep logs and installers outside the project folder.' }
foreach ($name in @('logs', 'delivery', 'tools')) { New-Item -ItemType Directory -Force -Path (Join-Path $ArchiveRoot $name) | Out-Null }

$env:PYTHONUTF8 = '1'
$env:NODE_OPTIONS = (($env:NODE_OPTIONS + ' --no-experimental-webstorage').Trim())
$env:D2RHUB_PROCESSOR_REPO = $ProcessorRepo
$env:D2RHUB_ASCII_TEST_CWD = [IO.Path]::GetPathRoot($ArchiveRoot)
Remove-Item Env:D2RHUB_PROCESSOR_PREBUILT, Env:CARGO_TARGET_DIR -ErrorAction SilentlyContinue
$python = (Get-Command -Name $PythonExe -CommandType Application -ErrorAction Stop | Select-Object -First 1).Source
$env:PATH = (Split-Path $python) + ';' + $env:PATH
$commands = [Collections.Generic.List[object]]::new()

function Run([string]$Name, [string]$File, [string[]]$Arguments, [string]$Directory = $source) {
    $log = Join-Path $ArchiveRoot "logs/$Name.log"
    if (Test-Path -LiteralPath $log) { throw "Refusing to overwrite $log. Use a new archive folder." }
    $command = (Get-Command -Name $File -CommandType Application -ErrorAction Stop | Select-Object -First 1).Source
    Write-Output "START $Name"
    $timer = [Diagnostics.Stopwatch]::StartNew()
    Push-Location -LiteralPath $Directory
    # Windows PowerShell 5 turns native stderr into errors; the exit code decides.
    $ErrorActionPreference = 'Continue'
    try { $global:LASTEXITCODE = $null; & $command @Arguments *> $log; $code = $global:LASTEXITCODE } finally { Pop-Location; $ErrorActionPreference = 'Stop' }
    $seconds = [int]$timer.Elapsed.TotalSeconds
    $commands.Add([ordered]@{ name = $Name; command = "$File $($Arguments -join ' ')"; seconds = $seconds; exitCode = $code; log = $log })
    $commands | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $ArchiveRoot 'verification.json') -Encoding UTF8
    Write-Output "END $Name exit=$code seconds=$seconds"
    if ($code -ne 0) { Get-Content -LiteralPath $log -Tail 35; throw "Failed: $Name ($code). See $log." }
}
function Assert-Clean([string]$Repo) {
    if (& git -C $Repo status --porcelain) { throw "Commit the reviewed changes in $Repo first; the installer must match a commit." }
}

Assert-Clean $source
$commit = (& git -C $source rev-parse HEAD).Trim()
& git -C $source merge-base --is-ancestor $info.upstreamCommit $commit
if ($LASTEXITCODE -ne 0) { throw 'This commit does not contain the recorded upstream commit.' }
Run 'processor-check' $python @('scripts/zh-tw/check-processor.py', '--repo', $ProcessorRepo)
if (-not (Test-Path -LiteralPath (Join-Path $source 'node_modules'))) { Run 'npm-ci' 'npm.cmd' @('ci', '--no-audit', '--no-fund') }
Run 'processor-release' $python @('scripts/build-bundled-processor.py')
if (-not $SkipTests) {
    $hub = @('--manifest-path', (Join-Path $source 'src-tauri/Cargo.toml'))
    $processorManifest = @('--manifest-path', (Join-Path $ProcessorRepo 'Cargo.toml'))
    # One upstream test needs an ASCII working directory, even when the source is in a Unicode folder.
    $runner = Join-Path $ArchiveRoot 'tools/cargo-test-runner.toml'
    $runnerArguments = @('powershell.exe', '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', (Join-Path $PSScriptRoot 'ascii-test-runner.ps1'))
    [IO.File]::WriteAllText($runner, "[target.x86_64-pc-windows-msvc]`nrunner = " + ($runnerArguments | ConvertTo-Json -Compress), [Text.UTF8Encoding]::new($false))
    Run 'npm-check' 'npm.cmd' @('run', 'check')
    Run 'npm-build' 'npm.cmd' @('run', 'build')
    Run 'processor-fmt' 'cargo' (@('fmt') + $processorManifest + @('--', '--check'))
    Run 'processor-clippy' 'cargo' (@('clippy', '--locked') + $processorManifest + @('--all-targets', '--all-features', '--', '-D', 'warnings')) $ProcessorRepo
    Run 'processor-test' 'cargo' (@('--config', $runner, 'test', '--locked') + $processorManifest) $ProcessorRepo
    Run 'hub-fmt' 'cargo' (@('fmt') + $hub + @('--', '--check'))
    Run 'hub-clippy' 'cargo' (@('clippy', '--locked') + $hub + @('--all-targets', '--all-features', '--', '-D', 'warnings'))
    Run 'hub-test' 'cargo' (@('test', '--locked') + $hub)
}
$env:D2RHUB_PROCESSOR_PREBUILT = '1'
$started = [DateTime]::UtcNow
Run 'nsis-release' 'npm.cmd' @('run', 'build:nsis')
Assert-Clean $source
Assert-Clean $ProcessorRepo
$built = Get-Item -LiteralPath (Join-Path $source "src-tauri/target/release/bundle/nsis/D2RHub_${version}_x64-setup.exe")
if ($built.LastWriteTimeUtc -lt $started) { throw 'The installer predates this packaging run.' }
$destination = Join-Path $ArchiveRoot "delivery/D2RHub_${version}_$($info.revision)_x64-setup.exe"
if (Test-Path -LiteralPath $destination) { throw 'Delivery already exists; refusing to overwrite it.' }
Copy-Item -LiteralPath $built.FullName -Destination $destination
[ordered]@{
    upstream = $info; hubCommit = $commit; processorCommit = (& git -C $ProcessorRepo rev-parse HEAD).Trim()
    processorSha256 = (Get-FileHash -LiteralPath (Join-Path $source 'src-tauri/processor/d2r-audio-mod.exe') -Algorithm SHA256).Hash
    installer = $destination; bytes = $built.Length; sha256 = (Get-FileHash -LiteralPath $destination -Algorithm SHA256).Hash
    signature = (Get-AuthenticodeSignature -LiteralPath $destination).Status.ToString(); built = [DateTimeOffset]::Now.ToString('o')
} | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $ArchiveRoot 'delivery/build-manifest.json') -Encoding UTF8
Write-Output "DELIVERED $destination"
