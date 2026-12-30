# Preview integration of the desktop milling branch using Git's own merge engine.
# No index, checkout, local branch, remote branch or worktree changes.
[CmdletBinding()]
param(
    [string]$Feature = 'fusion-ui',
    [string]$Source = 'upstream/main',
    [switch]$Offline
)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false

function Read-MillingGit {
    param([string[]]$Arguments)
    $result = & git @Arguments
    if ($LASTEXITCODE -ne 0) { throw ('git failed while running ' + $Arguments[0]) }
    return $result
}

function Resolve-MillingHead {
    param([string]$Name)
    return Read-MillingGit -Arguments @('rev-parse','--verify','--end-of-options',($Name + '^{commit}'))
}

Push-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
try {
    $before = Resolve-MillingHead $Feature
    if (!$Offline) {
        if ($Source -ne 'upstream/main') { throw 'Use -Offline with an explicit local source ref.' }
        $url = Read-MillingGit -Arguments @('remote','get-url','upstream')
        if ($url -notmatch '^(?:https://github\.com/|git@github\.com:|ssh://git@github\.com/)NeoTech/Camcraft(?:\.git)?/?$') {
            throw 'Check the upstream remote before fetching. Expected NeoTech/Camcraft.'
        }
        Read-MillingGit -Arguments @('fetch','--no-tags','upstream','refs/heads/main:refs/remotes/upstream/main') | Out-Host
    }
    $incoming = Resolve-MillingHead $Source
    $base = Read-MillingGit -Arguments @('merge-base',$before,$incoming)
    $count = Read-MillingGit -Arguments @('rev-list','--count',($before+'..'+$incoming))
    $ours = @(Read-MillingGit -Arguments @('diff','--no-renames','--name-only',$base,$before,'--'))
    $theirs = @(Read-MillingGit -Arguments @('diff','--no-renames','--name-only',$base,$incoming,'--'))
    $overlap = @($ours | Where-Object { $_ -cin $theirs })
    Write-Output "Feature $before"
    Write-Output "Source  $incoming"
    Write-Output "$count incoming commits and $($theirs.Count) incoming paths. $($overlap.Count) paths changed on both branches."
    foreach ($file in $overlap) { Write-Output "  Review  $file" }
    $preview = @(& git merge-tree --write-tree --name-only --no-messages $before $incoming)
    $result = $LASTEXITCODE
    if ($result -eq 1) {
        Write-Output 'Manual conflict resolution required.'
        $preview | Select-Object -Skip 1 | ForEach-Object { if ($_) { Write-Output "  Conflict  $_" } }
        exit 1
    }
    if ($result -ne 0 -or $preview.Count -eq 0) {
        throw 'Git could not preview the merge. Check Git version and repository history.'
    }
    $tree = $preview[0]
    $removed = @(Read-MillingGit -Arguments @('diff','--no-renames','--name-only','--diff-filter=D',$before,$tree,'--'))
    foreach ($file in $removed) {
        if ($file -cin $ours) { Write-Output "  Inspect removed fork path  $file" }
    }
    Write-Output 'No textual conflicts. Run the milling and post regressions on the integration branch before publishing.'
    exit 0
} catch {
    [Console]::Error.WriteLine($_.Exception.Message)
    exit 2
} finally {
    Pop-Location
}
