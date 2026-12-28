param(
    [string]$ArchiveRoot = '',
    [string]$ProcessorRepo = '',
    [string]$PythonExe = 'python',
    [string]$CargoTargetDir = '',
    [string]$ProcessorCargoTargetDir = ''
)
$ErrorActionPreference = 'Stop'
$archiveRoots = @('E:\ClaudeTemp\ProjectArchives\', 'E:\CodexTemp\ProjectArchives\')
function Test-ArchivePath([string]$Path) { foreach ($root in $archiveRoots) { if ($Path.StartsWith($root, [StringComparison]::OrdinalIgnoreCase)) { return $true } }; return $false }
$source = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
$info = Get-Content -LiteralPath (Join-Path $source 'src/localization/buildInfo.json') -Raw -Encoding UTF8 | ConvertFrom-Json
if (-not $ArchiveRoot) {
    $ArchiveRoot = Join-Path 'E:\ClaudeTemp\ProjectArchives' ((Get-Date -Format 'yyyyMMdd') + '_D2RHub_繁中整合\' + (Get-Date -Format 'HHmmss'))
}
$ArchiveRoot = [System.IO.Path]::GetFullPath($ArchiveRoot)
if (-not (Test-ArchivePath $ArchiveRoot)) { throw 'ArchiveRoot must stay in E:\ClaudeTemp\ProjectArchives or E:\CodexTemp\ProjectArchives.' }
New-Item -ItemType Directory -Force -Path $ArchiveRoot | Out-Null
foreach ($name in @('logs','build','delivery','tools','tests')) { New-Item -ItemType Directory -Force -Path (Join-Path $ArchiveRoot $name) | Out-Null }
$env:PYTHONUTF8 = '1'
$env:npm_config_cache = Join-Path $ArchiveRoot 'tools/npm-cache'
$env:PATH = (Split-Path (Get-Command node.exe).Source) + ';' + $env:PATH
$nodeVersion = (& node --version | Select-Object -Last 1).Trim()
if ($LASTEXITCODE -ne 0 -or $nodeVersion -notmatch '^v(\d+)\.') { throw 'Cannot read the installed Node.js version.' }
$nodeMajor = [int]$Matches[1]
if ($nodeMajor -lt 20) { throw 'Node.js 20 or newer is required.' }
if ($nodeMajor -ge 22) { $env:NODE_OPTIONS = (($env:NODE_OPTIONS + ' --no-experimental-webstorage').Trim()) }
$env:CARGO_BUILD_JOBS = '4'
$env:VITEST_MAX_FORKS = '2'
$env:VITEST_MAX_THREADS = '2'
$commands = [System.Collections.Generic.List[object]]::new()
function Run([string]$Name, [string]$File, [string[]]$Arguments, [string]$Directory) {
    $log = Join-Path $ArchiveRoot ('logs/' + $Name + '.log')
    if (Test-Path -LiteralPath $log) { throw "Refusing to overwrite previous log: $log. Use a new archive task directory." }
    $command = Get-Command -Name $File -CommandType Application -ErrorAction Stop
    $started = [DateTimeOffset]::Now
    Write-Output "START $Name"
    $priorErrorPreference = $ErrorActionPreference
    Push-Location -LiteralPath $Directory
    try {
        # Windows PowerShell 5 treats native stderr as ErrorRecord even on exit 0.
        # Keep the native exit code authoritative without hiding its output.
        $global:LASTEXITCODE = $null
        $ErrorActionPreference = 'Continue'
        & $command.Source @Arguments *> $log
        $code = $global:LASTEXITCODE
    } finally {
        $ErrorActionPreference = $priorErrorPreference
        Pop-Location
    }
    if ($null -eq $code) { throw "Cannot start native command: $File. See $log." }
    $commands.Add([ordered]@{ name=$Name; file=$File; arguments=$Arguments; directory=$Directory; started=$started.ToString('o'); finished=[DateTimeOffset]::Now.ToString('o'); exitCode=$code; log=$log })
    $commands | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $ArchiveRoot 'verification.json') -Encoding UTF8
    Write-Output "END $Name exit=$code"
    if ($code -ne 0) { Get-Content -LiteralPath $log -Tail 35; throw "Failed: $Name ($code)." }
}
$status = & git -c "safe.directory=$($source.Replace('\','/'))" -C $source status --porcelain
if ($LASTEXITCODE -ne 0 -or $status) { throw 'Commit the reviewed local changes before building; the snapshot is made from that complete local commit.' }
$commit = (& git -c "safe.directory=$($source.Replace('\','/'))" -C $source rev-parse HEAD).Trim()
& git -c "safe.directory=$($source.Replace('\','/'))" -C $source merge-base --is-ancestor $info.upstreamCommit $commit
if ($LASTEXITCODE -ne 0) { throw 'The local commit does not descend from the recorded upstream baseline.' }
$snapshot = Join-Path $ArchiveRoot 'build/source'
if (Test-Path -LiteralPath $snapshot) { throw 'Build snapshot already exists. Use a new archive task directory.' }
New-Item -ItemType Directory -Path $snapshot | Out-Null
$tar = Join-Path $ArchiveRoot 'build/source.tar'
& git -c "safe.directory=$($source.Replace('\','/'))" -C $source archive --format=tar -o $tar $commit
if ($LASTEXITCODE -ne 0) { throw 'Cannot archive the full local commit.' }
& tar -xf $tar -C $snapshot
if ($LASTEXITCODE -ne 0) { throw 'Cannot extract the source snapshot.' }
$createdProcessorSource = -not $ProcessorRepo
if ($createdProcessorSource) {
    $ProcessorRepo = Join-Path $ArchiveRoot 'processor-source'
    if (Test-Path -LiteralPath $ProcessorRepo) { throw 'Processor source path already exists; pass -ProcessorRepo explicitly or use a new archive task.' }
    Run 'processor-clone' 'git' @('clone','https://github.com/gjy991229/d2r-audio-mod.git',$ProcessorRepo) $ArchiveRoot
    Run 'processor-checkout' 'git' @('-C',$ProcessorRepo,'checkout','--detach',$info.processorUpstreamCommit) $ArchiveRoot
}
$ProcessorRepo = (Resolve-Path -LiteralPath $ProcessorRepo).Path
Run 'processor-customize' $PythonExe @((Join-Path $snapshot 'scripts/zh-tw/customize-processor.py'),'--repo',$ProcessorRepo) $snapshot
if ($createdProcessorSource) {
    Run 'processor-normalize-format' 'cargo' @('fmt','--manifest-path',(Join-Path $ProcessorRepo 'Cargo.toml')) $snapshot
    Run 'processor-stage' 'git' @('-C',$ProcessorRepo,'add','README.md','src/generator.rs','src/generator/hostile.rs','src/main.rs','src/gui.rs') $snapshot
    Run 'processor-commit' 'git' @('-C',$ProcessorRepo,'-c','user.name=Codex','-c','user.email=codex@local.invalid','commit','-m','Apply reviewed local processor customization') $snapshot
}
$processorStatus = & git -C $ProcessorRepo status --porcelain
if ($LASTEXITCODE -ne 0 -or $processorStatus) { throw 'Commit the complete reviewed processor customization before building.' }
$processorCommit = (& git -C $ProcessorRepo rev-parse HEAD).Trim()
$processorTree = (& git -C $ProcessorRepo rev-parse 'HEAD^{tree}').Trim()
if ($info.processorCustomTree -and $processorTree -ne $info.processorCustomTree) { throw 'Processor source tree differs from the reviewed customization in buildInfo.json.' }
$priorErrorPreference = $ErrorActionPreference
try {
    $ErrorActionPreference = 'Continue'
    & $PythonExe -c 'import sys, requests; assert sys.prefix != sys.base_prefix' 2>$null
    $preparedVenvExit = $LASTEXITCODE
} finally { $ErrorActionPreference = $priorErrorPreference }
if ($preparedVenvExit -eq 0) {
    $python = (Resolve-Path -LiteralPath $PythonExe).Path
    $env:PATH = (Split-Path $python) + ';' + $env:PATH
    Run 'python-environment' $python @('--version') $snapshot
} else {
    $venv = Join-Path $ArchiveRoot 'tools/python-build'
    Run 'python-venv' $PythonExe @('-m','venv',$venv) $snapshot
    $python = Join-Path $venv 'Scripts/python.exe'
    $env:PATH = (Join-Path $venv 'Scripts') + ';' + $env:PATH
    Run 'python-dependencies' $python @('-m','pip','install','-r','scripts/publisher-requirements.txt') $snapshot
}
Run 'python-dependency-versions' $python @('-m','pip','freeze') $snapshot
Run 'npm-ci' 'npm.cmd' @('ci','--no-audit','--no-fund') $snapshot
Run 'npm-build' 'npm.cmd' @('run','build') $snapshot
Run 'npm-check' 'npm.cmd' @('run','check') $snapshot
if (-not $ProcessorCargoTargetDir) { $ProcessorCargoTargetDir = Join-Path $ArchiveRoot 'build/processor-target' }
$ProcessorCargoTargetDir = [System.IO.Path]::GetFullPath($ProcessorCargoTargetDir)
if (-not (Test-ArchivePath $ProcessorCargoTargetDir)) { throw 'ProcessorCargoTargetDir must stay in E:\ClaudeTemp\ProjectArchives or E:\CodexTemp\ProjectArchives.' }
$env:CARGO_TARGET_DIR = $ProcessorCargoTargetDir
$env:D2RHUB_PROCESSOR_TARGET_DIR = $env:CARGO_TARGET_DIR
Run 'processor-fmt' 'cargo' @('fmt','--manifest-path',(Join-Path $ProcessorRepo 'Cargo.toml'),'--','--check') $snapshot
Run 'processor-clippy' 'cargo' @('clippy','--locked','--manifest-path',(Join-Path $ProcessorRepo 'Cargo.toml'),'--all-targets','--all-features','--','-D','warnings') $snapshot
$runner = @('powershell.exe','-NoProfile','-ExecutionPolicy','Bypass','-File',(Join-Path $snapshot 'scripts/zh-tw/ascii-test-runner.ps1'))
$runnerConfig = Join-Path $ArchiveRoot 'tools/cargo-test-runner.toml'
[IO.File]::WriteAllText($runnerConfig, ('[target.x86_64-pc-windows-msvc]' + [Environment]::NewLine + 'runner = ' + ($runner | ConvertTo-Json -Compress)), [Text.UTF8Encoding]::new($false))
$env:D2RHUB_ASCII_TEST_CWD = ($archiveRoots | Where-Object { $ArchiveRoot.StartsWith($_, [StringComparison]::OrdinalIgnoreCase) } | Select-Object -First 1).TrimEnd('\')
Run 'processor-test' 'cargo' @('--config',$runnerConfig,'test','--locked','--manifest-path',(Join-Path $ProcessorRepo 'Cargo.toml')) $snapshot
$env:D2RHUB_PROCESSOR_REPO = $ProcessorRepo
Run 'processor-release' 'npm.cmd' @('run','build:processor') $snapshot
$env:D2RHUB_PROCESSOR_PREBUILT = '1'
if (-not $CargoTargetDir) { $CargoTargetDir = Join-Path $ArchiveRoot 'build/target' }
$CargoTargetDir = [System.IO.Path]::GetFullPath($CargoTargetDir)
if (-not (Test-ArchivePath $CargoTargetDir)) { throw 'CargoTargetDir must stay in E:\ClaudeTemp\ProjectArchives or E:\CodexTemp\ProjectArchives.' }
$env:CARGO_TARGET_DIR = $CargoTargetDir
$cargoManifest = Join-Path $snapshot 'src-tauri/Cargo.toml'
Run 'cargo-fmt' 'cargo' @('fmt','--manifest-path',$cargoManifest,'--','--check') $snapshot
Run 'cargo-clippy' 'cargo' @('clippy','--locked','--manifest-path',$cargoManifest,'--all-targets','--all-features','--','-D','warnings') $snapshot
Run 'cargo-test' 'cargo' @('test','--locked','--manifest-path',$cargoManifest) $snapshot
$nsisStarted = [DateTime]::UtcNow
Run 'nsis-release' 'npm.cmd' @('run','build:nsis') $snapshot
$installers = @(Get-ChildItem -LiteralPath (Join-Path $env:CARGO_TARGET_DIR 'release/bundle/nsis') -Filter '*-setup.exe')
if ($installers.Count -ne 1) { throw 'Expected exactly one newly built NSIS installer.' }
if ($installers[0].LastWriteTimeUtc -lt $nsisStarted) { throw 'The NSIS file predates this packaging run.' }
$filename = 'D2RHub_' + $info.upstreamVersion + '_' + $info.revision + '_x64-setup.exe'
$destination = Join-Path $ArchiveRoot ('delivery/' + $filename)
if (Test-Path -LiteralPath $destination) { throw 'Delivery already exists; refusing to overwrite it.' }
Copy-Item -LiteralPath $installers[0].FullName -Destination $destination
$installer = Get-Item -LiteralPath $destination
$signature = Get-AuthenticodeSignature -LiteralPath $destination
$processor = Join-Path $snapshot 'src-tauri/processor/d2r-audio-mod.exe'
$manifest = [ordered]@{ upstream=$info; localCommit=$commit; sourceArchiveSha256=(Get-FileHash -LiteralPath $tar -Algorithm SHA256).Hash; processorCommit=(& git -C $ProcessorRepo rev-parse HEAD).Trim(); processorSha256=(Get-FileHash -LiteralPath $processor -Algorithm SHA256).Hash; installer=$destination; bytes=$installer.Length; sha256=(Get-FileHash -LiteralPath $destination -Algorithm SHA256).Hash; signature=$signature.Status.ToString(); built=[DateTimeOffset]::Now.ToString('o') }
$manifest | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $ArchiveRoot 'delivery/build-manifest.json') -Encoding UTF8
Write-Output "DELIVERED $destination"
