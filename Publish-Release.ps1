# Run from a normal PowerShell session after quitting the older notch.
$ErrorActionPreference = 'Stop'
$projectRoot = $PSScriptRoot
Set-Location -LiteralPath $projectRoot

$gitCommand = Get-Command git.exe -ErrorAction SilentlyContinue
$gitExe = if ($gitCommand) { $gitCommand.Source } else { $null }
if (!$gitExe) {
    $gitCandidates = @(
        "$env:ProgramFiles\Git\cmd\git.exe",
        "$env:LOCALAPPDATA\Programs\Git\cmd\git.exe",
        'C:\Program Files\WindowsApps\OpenAI.CodexPrimaryRuntime.v26-1123-915-0_26.1123.915.0_x64__3k8sg7r9htsxt\dependencies\native\git\cmd\git.exe'
    )
    $gitExe = $gitCandidates | Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } | Select-Object -First 1
}
if (!$gitExe) { throw 'Git was not found. Install Git for Windows from https://git-scm.com/download/win, reopen PowerShell and retry.' }
Write-Host "Using Git: $gitExe"

function Invoke-ProjectGit {
    param([Parameter(ValueFromRemainingArguments = $true)][string[]]$GitArguments)
    & $gitExe -c "safe.directory=$projectRoot" @GitArguments
    if ($LASTEXITCODE -ne 0) { throw "Git failed: $($GitArguments -join ' ')" }
}

$version = (Get-Content -LiteralPath 'package.json' -Raw | ConvertFrom-Json).version
$tag = "v$version"
if (!(Test-Path -LiteralPath 'release/To-Do-Notch.exe')) { throw 'Final executable is missing.' }
$recordedHash = (Get-Content -LiteralPath 'release/To-Do-Notch.exe.sha256' -Raw).Split(' ')[0]
$actualHash = (Get-FileHash -LiteralPath 'release/To-Do-Notch.exe' -Algorithm SHA256).Hash
if ($recordedHash -ne $actualHash) { throw 'Final executable checksum differs.' }
$branch = Invoke-ProjectGit branch --show-current
if ($branch.Trim() -ne 'main') { throw 'Switch to main before publishing.' }
$remote = Invoke-ProjectGit remote get-url origin
if ($remote.Trim() -ne 'https://github.com/abardhan101/to-do-notch.git') { throw 'Unexpected GitHub destination.' }

# These are the old standalone builds in the project root only.
Get-ChildItem -LiteralPath $projectRoot -File -Filter 'To-Do-Notch-*.exe' | ForEach-Object {
    try { Remove-Item -LiteralPath $_.FullName -Force }
    catch { throw 'Quit the older notch from its tray menu, then run this script again.' }
}

Invoke-ProjectGit fetch origin main --tags
Invoke-ProjectGit merge-base --is-ancestor FETCH_HEAD HEAD
Invoke-ProjectGit add --all
& $gitExe -c "safe.directory=$projectRoot" diff --cached --quiet
if ($LASTEXITCODE -eq 1) {
    Invoke-ProjectGit commit -m "Release v$version with music, local time and weather"
} elseif ($LASTEXITCODE -ne 0) { throw 'Could not inspect staged changes.' }

$head = Invoke-ProjectGit rev-parse HEAD
& $gitExe -c "safe.directory=$projectRoot" show-ref --verify --quiet "refs/tags/$tag"
if ($LASTEXITCODE -eq 0) {
    $tagCommit = Invoke-ProjectGit rev-list -n 1 $tag
    if ($tagCommit.Trim() -ne $head.Trim()) { throw 'Version tag already points to another commit. Choose a new version.' }
} else {
    Invoke-ProjectGit tag -a $tag -m "To-Do Notch $version"
}

Invoke-ProjectGit push --atomic origin HEAD:main "refs/tags/$tag"
Write-Host 'Source and version tag pushed. GitHub Actions will build and publish the download.'
Write-Host 'https://github.com/abardhan101/to-do-notch/actions'
Write-Host 'https://github.com/abardhan101/to-do-notch/releases/latest'
