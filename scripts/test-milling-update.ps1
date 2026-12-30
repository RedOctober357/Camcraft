# On-demand verification of a candidate CamCraft milling update.
# Invoke with pwsh -NoProfile -File scripts/test-milling-update.ps1.
[CmdletBinding()]
param(
    [ValidateRange(1, 32)][int]$Jobs = 1,
    [switch]$Screenshots,
    [string]$MillPost,
    [string]$WorkOffsets
)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false

if ($MillPost -or $WorkOffsets) {
    if (!$MillPost -or !$WorkOffsets) { throw 'Supply both -MillPost and -WorkOffsets.' }
    $post = Get-Item -LiteralPath $MillPost
    if ($post.PSIsContainer -or $post.Extension -ne '.cps') {
        throw 'Choose a trusted CamCraft milling post (.cps).'
    }
    $pairs = @($WorkOffsets.Split(',') | ForEach-Object { $_.Trim() })
    foreach ($pair in $pairs) {
        if ($pair -notmatch '^[1-9][0-9]*=[^=,\r\n]+$') { throw 'Expected comma-separated number=label pairs.' }
    }
}

function Invoke-MillingSuite {
    param([string]$Package, [string[]]$Filters, [string[]]$Required, [string]$Log, [string]$TestTarget)
    # Keep --lib as one argument when the conditional returns a single value.
    [string[]]$suite = if ($TestTarget) { '--test', $TestTarget } else { '--lib' }
    $lines = [System.Collections.Generic.List[string]]::new()
    & cargo test --locked -p $Package @suite -j $Jobs -- --test-threads=1 --format pretty @Filters 2>&1 |
        ForEach-Object {
            $line = "$_"
            $lines.Add($line)
            if ($line -match '^(running |test result:|error| +Compiling camcraft-|test .* FAILED)') {
                Write-Host $line
            }
        }
    $result = $LASTEXITCODE
    [IO.File]::WriteAllLines($Log, $lines)
    if ($result -ne 0) { throw "$Package failed. See $Log" }
    # A filter with no matching tests exits successfully. Treat a missing
    # suite as a failed check even when other matching tests ran.
    $passed = @($lines | Where-Object { $_ -match '^test .* \.\.\. ok$' })
    foreach ($token in $Required) {
        if (!($passed -match [regex]::Escape($token))) {
            throw "No passing test matched $token. Inspect the test names and $Log"
        }
    }
}

$root = Join-Path ([IO.Path]::GetTempPath()) ('camcraft-mill-check-' + [guid]::NewGuid().ToString('N'))
[IO.Directory]::CreateDirectory($root) | Out-Null
$save = @{}
function Set-MillingEnv {
    param([string]$Key, $Value)
    if ([string]::IsNullOrEmpty($Value)) { $Value = [System.Management.Automation.Language.NullString]::Value }
    if (!$save.ContainsKey($Key)) { $save[$Key] = [Environment]::GetEnvironmentVariable($Key, 'Process') }
    [Environment]::SetEnvironmentVariable($Key, $Value, 'Process')
}

Push-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
try {
    Write-Host "Isolated configuration, logs and requested captures in $root"
    foreach ($key in 'CONFIG_DIR','MACHINES','TOOLS','COMPONENTS','RECIPES','FIXTURES','POSTS','UI_LINK_DIR') {
        $folder = Join-Path $root $key
        [IO.Directory]::CreateDirectory($folder) | Out-Null
        Set-MillingEnv "CAMCRAFT_$key" $folder
    }
    Set-MillingEnv 'CAMCRAFT_THEMES' (Resolve-Path -LiteralPath 'assets/themes').Path
    Set-MillingEnv 'CAMCRAFT_UI_LINK' 'off'
    Set-MillingEnv 'CAMCRAFT_NO_SEED' '1'
    Set-MillingEnv 'CAMCRAFT_NO_SCCACHE' '1'
    Set-MillingEnv 'RUST_MIN_STACK' '16777216'
    Set-MillingEnv 'CARGO_INCREMENTAL' '0'
    foreach ($key in 'MCP_PORT','MILL_PREFS','MILL_JOBS','MILL_SAMPLE','MILL_OP','MILL_OFFSET','MILL_FIND_OFFSET','MILL_REFERENCE','MILL_NARROW','MILL_ZOOM') {
        Set-MillingEnv "CAMCRAFT_$key" ''
    }

    Invoke-MillingSuite -Package 'camcraft-app' -Log (Join-Path $root 'app.log') -Filters @(
        'post','prefs','setup_offsets','setup_wcs','first_setup'
    ) -Required @('posting::','post_store::')

    Invoke-MillingSuite -Package 'camcraft-ui' -Log (Join-Path $root 'ui.log') -Filters @(
        'post_pick::default_post','first_setup','post_process_window::library','structural::folder_refresh',
        'settings_window::appearance_picks_show_at_once_are_kept_on_apply_and_reset',
        'mill_tabs','mill_tool','milling::','mill_workspace','setup_home::mill','setup_home::compact','milling_offset_filter',
        'searchable_combo','source_size','faint_ink::','window_chrome::','setup_wcs','catalog_filters::mill_','viewport_hud::mill_cube','viewport_hud::mill_corner'
    ) -Required @(
        'post_pick::default_post::','::milling::ribbon::behavior::','::milling::browser::',
        '::mill_tabs::tests::compact::','::catalog_filters::mill_picker::','::mill_workspace::sidebars::',
        '::mill_workspace::desktop::','viewport_hud::mill_corner::tests::',
        'switching_to_turning_and_back_restores_the_right_workspace',
        'post_caption_keeps_the_script_name_and_registry_warnings',
        'only_disabled_states_paint_the_faint_ink',
        'every_window_is_built_by_the_shared_component',
        'slate_uses_the_native_theme_schema',
        'appearance_picks_show_at_once_are_kept_on_apply_and_reset',
        'appearance_reset_respects_the_host_and_the_saved_choice_until_ok',
        'work_offset_search_starts_typing_in_the_full_setup_and_can_undo'
    )
    Invoke-MillingSuite -Package 'camcraft-ui' -TestTarget 'theme_files' -Log (Join-Path $root 'theme.log') `
        -Filters @('colour_literals::') -Required @('no_colour_literal_outside_the_allowed_rows')
    if ($Screenshots) {
        Set-MillingEnv 'CAMCRAFT_MILL_REBUILD_PATHS' '1'
        foreach ($name in 'desktop','small','classic','turning') {
            $folder = Join-Path $root $name
            Set-MillingEnv 'CAMCRAFT_MILL_SHOTS' $folder
            Set-MillingEnv 'CAMCRAFT_MILL_REFERENCE' $(if ($name -eq 'classic') { 'original' } elseif ($name -eq 'turning') { 'turning' } else { '' })
            if ($name -eq 'turning') {
                $sample = Resolve-Path -LiteralPath 'examples/catalog/turning/bushing/bushing.camproj'
                Set-MillingEnv 'CAMCRAFT_MILL_SAMPLE' $sample.Path
                Set-MillingEnv 'CAMCRAFT_MILL_OP' 'Bore finish'
            }
            Set-MillingEnv 'CAMCRAFT_MILL_NARROW' $(if ($name -eq 'small') { '1' } else { '' })
            Set-MillingEnv 'CAMCRAFT_MILL_FULL_HD' $(if ($name -eq 'desktop') { '1' } else { '' })
            Invoke-MillingSuite -Package 'camcraft-ui' -Log (Join-Path $root "$name.log") -Filters @(
                '--ignored','render_mill_workspace'
            ) -Required @('::render_mill_workspace')
            $images = if ($name -in 'classic','turning') { @('tool') } else { @('tool','setup','heights','library') }
            foreach ($image in $images) {
                $path = Join-Path $folder "$image.png"
                if (!(Test-Path -LiteralPath $path -PathType Leaf)) { throw "Missing capture $path" }
            }
        }
        Write-Host "Inspect the desktop, small, classic and turning folders under $root before accepting the update."
    }
    if ($MillPost) {
        # Use a trusted, installed CamCraft post. Only the library sample
        # sees this folder, and the preferences file is disposable.
        $prefs = Join-Path $root 'library-sample.json'
        @{
            format = 'camcraft-prefs/1'
            defaultPost = $post.FullName
            checkForUpdates = $false
            showStartTip = $false
            reopenLastProject = $false
        } | ConvertTo-Json | Set-Content -LiteralPath $prefs -Encoding utf8NoBOM
        Set-MillingEnv 'CAMCRAFT_MILL_PREFS' $prefs
        Set-MillingEnv 'CAMCRAFT_POSTS' $post.DirectoryName
        $before = (Get-FileHash -LiteralPath $post.FullName -Algorithm SHA256).Hash
        foreach ($pair in $pairs) {
            $id, $label = $pair.Split('=', 2)
            Set-MillingEnv 'CAMCRAFT_MILL_OFFSET' $pair
            $log = Join-Path $root "post-offset-$id.log"
            Invoke-MillingSuite -Package 'camcraft-ui' -Log $log -Filters @(
                '--ignored', '--show-output', 'installed_library_sample'
            ) -Required @('::installed_library_sample')
            $report = [IO.File]::ReadAllText($log)
            if ($report -notmatch ("Work offset $id of [0-9]+ = " + [regex]::Escape($label) + '(?:\r?\n|$)')) {
                throw "The installed post check did not confirm $pair. See $log"
            }
            Write-Host "Verified work offset $id = $label"
        }
        if ($before -ne (Get-FileHash -LiteralPath $post.FullName -Algorithm SHA256).Hash) {
            throw 'The post file changed during verification. Inspect it before continuing.'
        }
    }
    Write-Host 'Focused tests passed. Run the repository checks and verify the packaged app next.'
} finally {
    foreach ($key in $save.Keys) {
        $old = $save[$key]
        if ($null -eq $old) { $old = [System.Management.Automation.Language.NullString]::Value }
        [Environment]::SetEnvironmentVariable($key, $old, 'Process')
    }
    Pop-Location
}
