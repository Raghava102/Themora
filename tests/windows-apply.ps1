# Applies a theme with the built app, checks Windows really changed, then
# undoes it and checks everything is back. Runs on GitHub's Windows machines.
param([string]$Exe)
$ErrorActionPreference = 'Stop'

function Run([string]$a) {
    $p = Start-Process $Exe -ArgumentList $a -Wait -PassThru -NoNewWindow -RedirectStandardOutput out.txt -RedirectStandardError err.txt
    Get-Content out.txt, err.txt
    if ($p.ExitCode -ne 0) { throw "themora $a failed ($($p.ExitCode))" }
}
function U32($v) { if ($null -eq $v) { return $null }; $n = [int64]$v; if ($n -lt 0) { $n += 4294967296 }; return $n }
function Get($path, $name) { (Get-ItemProperty -Path $path -Name $name -ErrorAction SilentlyContinue).$name }
function Check($ok, $what) { if (-not $ok) { throw "FAILED: $what" } else { Write-Host "ok: $what" } }

$P = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
$D = 'HKCU:\Software\Microsoft\Windows\DWM'
$C = 'HKCU:\Control Panel\Cursors'
New-Item -Path $P -Force | Out-Null; New-Item -Path $D -Force | Out-Null

# a Windows Terminal and VS Code settings file, as a user might have them
$wt = "$env:LOCALAPPDATA\Microsoft\Windows Terminal"
New-Item -ItemType Directory -Force $wt | Out-Null
Set-Content "$wt\settings.json" "{ // mine`n `"profiles`": { `"defaults`": { `"colorScheme`": `"Campbell`" }, `"list`": [] },`n `"schemes`": [], }"
$vs = "$env:APPDATA\Code\User"
New-Item -ItemType Directory -Force $vs | Out-Null
Set-Content "$vs\settings.json" '{ "editor.fontSize": 14, "workbench.colorTheme": "Monokai" }'

$before = @{
    light  = Get $P 'AppsUseLightTheme'
    accent = U32 (Get $D 'AccentColor')
    arrow  = Get $C 'Arrow'
    wall   = Get 'HKCU:\Control Panel\Desktop' 'WallPaper'
}
Write-Host "before: $($before | ConvertTo-Json -Compress)"

Run '--apply nord wallpaper,mode,accent,titlebars,cursor,terminal,vscode'
Check ((Get $P 'AppsUseLightTheme') -eq 0) 'dark mode on'
Check ((U32 (Get $D 'AccentColor')) -eq 4290879873) 'accent is Nord blue (0xFFC1A181)'
Check ((Get $D 'ColorPrevalence') -eq 1) 'title bars use the accent'
Check ((Get $C 'Arrow') -like '*Themora*arrow.cur') 'cursor file set'
Check (Test-Path (Get $C 'Arrow')) 'cursor file exists'
Check ((Get 'HKCU:\Control Panel\Desktop' 'WallPaper') -like '*Themora*nord*') 'wallpaper set'
Check ((Get-Content "$wt\settings.json" -Raw) -match '"colorScheme": "Themora Nord"') 'Windows Terminal scheme'
Check ((Get-Content "$vs\settings.json" -Raw) -match 'Default Dark Modern') 'VS Code theme'

Run '--apply catppuccin-latte mode,accent,terminal'
Check ((Get $P 'AppsUseLightTheme') -eq 1) 'second theme: light mode'

Run '--undo'
Check ((Get $P 'AppsUseLightTheme') -eq $before.light) 'mode back'
$acc = U32 (Get $D 'AccentColor')
Write-Host "accent after undo: $acc (before: $($before.accent))"
# On a fresh machine there was no AccentColor at all; Windows writes its own default
# back once ours is removed. Either way none of Themora's colours may remain.
Check (($acc -eq $before.accent) -or ($null -eq $before.accent -and $acc -notin @(4290879873, 4294272542))) 'accent back'
$pal = Get 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Accent' 'AccentPalette'
$mid = if ($pal) { '{0:x2}{1:x2}{2:x2}' -f $pal[12], $pal[13], $pal[14] } else { '' }
Write-Host "accent palette middle after undo: $mid"
Check ($mid -notin @('81a1c1', '1e66f5')) 'no Themora colour left in the accent palette'
Check ((Get $C 'Arrow') -eq $before.arrow) 'cursor back'
Check ((Get 'HKCU:\Control Panel\Desktop' 'WallPaper') -eq $before.wall) 'wallpaper back'
Check ((Get-Content "$wt\settings.json" -Raw) -match '"colorScheme": "Campbell"') 'Terminal scheme back'
Check (-not ((Get-Content "$wt\settings.json" -Raw) -match 'Themora')) 'no Themora left in Terminal'
Check ((Get-Content "$vs\settings.json" -Raw) -match 'Monokai') 'VS Code theme back'
Write-Host 'All checks passed.'
