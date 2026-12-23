# Check of the data directory migration (EPIC-028 TASK-567)

> **Note of 2026-12-22:** this check was written for version 0.7.0. The `engine` commands it uses no longer exist (ADR-0021), and the migration no longer touches engine records. Do not run the engine steps with a later build.


## Summary

- A manual check, done by the maintainer on a machine that already has a real data directory from a version before the rename. No test can stand in for it: the automated tests use temporary directories only and never touch the real one. An agent must not run any of it.
- The new build renames the folder `ps2-reforge` to `reforgeon` on its first start, never copying or deleting. It also sets aside the preparation record of every prepared engine, so that engine has to be prepared again (`reforgeon engine prepare`), which replaces its whole folder.
- What it proves depends on what your data holds. The plan asks for "Library, settings and saves present after the migration" (TASK-567) and lists "Migration proven by a person" as AC-7, signed by the maintainer. That is proved with any data that has a library and settings, and with saves when the game has them. The engine part (the record is set aside, `engine prepare` replaces the folder, a game built before still starts) is proved only if an engine was really prepared before. The file decides this from your data, skips what cannot be done, says why, and the sign-off table (section 10) records "not applicable, because ..." for each skipped item. A real prepared engine that was never tested stays recorded as untested: that is a gap to report, not a pass.
- Reports to the orchestrator hold only kinds and numbers. Some blocks print file names or game serials on your screen to help you; never copy those into a report.

## 0. How to use this file

- Use **Windows PowerShell 5.1** (`powershell.exe`, the blue console window; not PowerShell 7, not the ISE), with normal rights. Never run as administrator. Messages of Windows tools use the language of the system.
- Paste one block at a time and read its result. A block stops at its first error and prints `STOP:` in red. After a `STOP:` every later block refuses to run, also when you paste the set-up again, because the stop is kept in the window and, once the backup exists, in a file next to it (`<backup>.STOP.txt`). Do not work around it. Report it (section 8). Nothing in this file deletes or overwrites anything that exists.
- Every program is started by its full path from a variable, never by its name. Standard error of a program is never redirected: in PowerShell 5.1 a redirected error stream becomes a PowerShell error under `$ErrorActionPreference = 'Stop'` and hides the exit code (tested), so the file shows the output of each program unchanged, prints its exit code, and stops on a code that the step does not expect.
- Where a block must read an answer, it runs the program with `--json` and prints every line unchanged. A refused command ends with an error document (`error.code`); a failed job ends with a `job.failed` event that carries `code` (`crates/reforgeon-cli/src/app/mod.rs`, `note_terminal`); `engine status` answers with `data.state`; a finished job ends with `job.finished` and its `result`.
- Text in `<...>` is a placeholder: the block fails until you replace it.
- If you close the window, paste the set-up again and use the resume block of section 5. It checks the folders and the backup from disk and sets nothing by hand. It refuses if a stop was recorded.

## 1. Set up

Fill the placeholders. `$Old` is `reforge.exe` of version 0.6.0; `$New` and `$App` are `reforgeon.exe` and `reforgeon-app.exe` of the new portable archive `reforgeon-X.Y.Z-windows-x64-portable.zip`, extracted to a new folder; `$Serial` is the game to check (any game of the library; the file decides from your data what can be done with it); `$Backup` is a folder that does not exist yet, on a local drive (another drive is better), outside the data folder, not inside OneDrive or another synchronised folder (only OneDrive can be tested here; check any other sync tool yourself). It will hold saves and a private copy of each disc image.

```powershell
$Old        = '<FULL PATH of reforge.exe, version 0.6.0>'
$New        = '<FULL PATH of reforgeon.exe, new build>'
$App        = '<FULL PATH of reforgeon-app.exe, same folder as reforgeon.exe>'
$NewVersion = '<X.Y.Z of the new build>'
$Serial     = '<SERIAL of the game to check>'
$Backup     = '<NEW backup folder: a path that does not exist yet>'
$LocalApp   = [Environment]::GetFolderPath('LocalApplicationData')
$Data       = Join-Path $LocalApp 'ps2-reforge'
$Target     = Join-Path $LocalApp 'reforgeon'
```

Then paste the helpers once. They only read and compare, except `Copy-Tree`, which creates the new backup folder. The last line checks the window: PowerShell 5.1 console, not elevated, and `LOCALAPPDATA` equal to the real folder of this user. Pasting this block again never clears an earlier stop.

```powershell
$ErrorActionPreference = 'Stop'
if ($null -eq (Get-Variable -Name RfStop -Scope Global -ErrorAction SilentlyContinue)) { $global:RfStop = $false }
$RfProcs = 'reforge', 'reforgeon', 'reforgeon-app', 'ps2run'
$RfVars = 'REFORGEON_DATA_DIR', 'REFORGE_DATA_DIR', 'REFORGEON_OFFLINE', 'REFORGE_OFFLINE', 'REFORGEON_LOG', 'REFORGE_LOG'
function Test-Setup {
    $why = $null
    if ($PSVersionTable.PSVersion.Major -ne 5 -or $Host.Name -ne 'ConsoleHost') { $why = 'Use Windows PowerShell 5.1 in a console window (powershell.exe), not the ISE or PowerShell 7.' }
    elseif ([Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) { $why = 'This window is elevated. Open a normal window.' }
    elseif (-not $env:LOCALAPPDATA -or $env:LOCALAPPDATA.TrimEnd('\') -ne $LocalApp.TrimEnd('\') -or -not (Test-Path -LiteralPath $LocalApp -PathType Container)) { $why = 'LOCALAPPDATA is empty, changed or not the real folder of this user.' }
    if ($why) { $global:RfStop = $true; Write-Host "STOP: $why" -ForegroundColor Red }
}
function Stop-Check([string]$Why) {
    $global:RfStop = $true
    Write-Host "STOP: $Why" -ForegroundColor Red
    if ($global:RfBackupStarted) { try { [IO.File]::AppendAllText("$Backup.STOP.txt", "$(Get-Date -Format s) $Why`r`n") } catch { } }
}
function Run-Block([scriptblock]$Body) {
    if ($global:RfStop -or ($global:RfBackupStarted -and (Test-Path -LiteralPath "$Backup.STOP.txt"))) {
        Write-Host 'STOP: an earlier block failed or the set-up is not valid. Do not go on; report it (section 8).' -ForegroundColor Red
        return
    }
    try { & $Body } catch {
        if ($_.Exception.Message -like 'NOTREADY:*') { Write-Host $_.Exception.Message -ForegroundColor Yellow } else { Stop-Check $_.Exception.Message }
    }
}
function Rf {
    $ok = $args[0]; $exe = $args[1]; $rest = @($args | Select-Object -Skip 2)
    & $exe @rest
    $code = $LASTEXITCODE
    Write-Host "exit code: $code"
    if (@($ok) -notcontains $code) { throw "Unexpected exit code $code (expected $(@($ok) -join ' or '))." }
}
function Rj {
    $ok = $args[0]; $exe = $args[1]; $rest = @($args | Select-Object -Skip 2)
    $lines = @(& $exe '--json' @rest)
    $code = $LASTEXITCODE
    $lines | ForEach-Object { Write-Host $_ }
    Write-Host "exit code: $code"
    $doc = $null
    foreach ($l in $lines) { if ("$l" -match '^\s*\{') { try { $doc = "$l" | ConvertFrom-Json } catch { } } }
    if (@($ok) -notcontains $code) { throw "Unexpected exit code $code (expected $(@($ok) -join ' or '))." }
    # A refused command ends with an error document; a failed job ends with a job.failed event that carries the code.
    $ec = $null; $data = $null
    if ($doc) {
        if ($doc.error) { $ec = $doc.error.code } elseif ($doc.event -eq 'job.failed') { $ec = $doc.code }
        $data = if ($doc.result) { $doc.result } else { $doc.data }
    }
    [pscustomobject]@{ Code = $code; ErrorCode = $ec; Data = $data }
}
function Test-IsLink($Item) { [bool]($Item.Attributes -band [IO.FileAttributes]::ReparsePoint) }
function Get-Inventory([string]$Root) {
    $prefix = '\\?\' + $Root
    $top = New-Object IO.DirectoryInfo($prefix)
    if (-not $top.Exists) { throw 'The folder does not exist.' }
    if (Test-IsLink $top) { throw 'The folder itself is a link.' }
    $found = New-Object Collections.Generic.List[object]
    $stack = New-Object Collections.Generic.Stack[IO.DirectoryInfo]
    $stack.Push($top)
    while ($stack.Count) {
        $dir = $stack.Pop()
        foreach ($e in $dir.GetFileSystemInfos()) {
            $rel = $e.FullName.Substring($prefix.Length + 1)
            if (Test-IsLink $e) { throw "A link or junction is inside: $rel" }
            if ($e -is [IO.DirectoryInfo]) {
                $stack.Push($e)
                $found.Add([pscustomobject]@{ Rel = $rel; Dir = $true; Len = 0L })
            } else {
                $found.Add([pscustomobject]@{ Rel = $rel; Dir = $false; Len = [int64]$e.Length })
            }
        }
    }
    , $found.ToArray()
}
function Get-Summary($Inv) {
    $files = @($Inv | Where-Object { -not $_.Dir })
    $bytes = 0L; foreach ($f in $files) { $bytes += $f.Len }
    [pscustomobject]@{ Files = $files.Count; Folders = @($Inv | Where-Object { $_.Dir }).Count; Bytes = $bytes }
}
function Get-Sha([string]$Path) {
    $sha = [Security.Cryptography.SHA256]::Create()
    $s = [IO.File]::OpenRead('\\?\' + $Path)
    try { [BitConverter]::ToString($sha.ComputeHash($s)) } finally { $s.Dispose(); $sha.Dispose() }
}
function Compare-Tree([string]$A, [string]$B, [string[]]$Only = @('*'), [string[]]$Skip = @(), [string]$Manifest = '') {
    $keep = {
        param($r)
        foreach ($p in $Skip) { if ($r -like $p) { return $false } }
        foreach ($p in $Only) { if ($r -like $p) { return $true } }
        $false
    }
    $ia = @((Get-Inventory $A) | Where-Object { & $keep $_.Rel })
    $ib = @((Get-Inventory $B) | Where-Object { & $keep $_.Rel })
    $sa = Get-Summary $ia; $sb = Get-Summary $ib
    Write-Host ("first : {0} files, {1} folders, {2} bytes" -f $sa.Files, $sa.Folders, $sa.Bytes)
    Write-Host ("second: {0} files, {1} folders, {2} bytes" -f $sb.Files, $sb.Folders, $sb.Bytes)
    $map = @{}; foreach ($i in $ib) { $map[$i.Rel.ToLowerInvariant()] = $i }
    $diff = New-Object Collections.Generic.List[string]
    $lines = New-Object Collections.Generic.List[string]
    $lines.Add("$($sa.Files)|$($sa.Folders)|$($sa.Bytes)")
    foreach ($i in $ia) {
        $o = $map[$i.Rel.ToLowerInvariant()]
        $map.Remove($i.Rel.ToLowerInvariant())
        if ($null -eq $o) { $diff.Add("missing in second: $($i.Rel)"); continue }
        if ($i.Dir -ne $o.Dir -or $i.Len -ne $o.Len) { $diff.Add("kind or size differs: $($i.Rel)"); continue }
        if ($i.Dir) { $lines.Add("D|0|$($i.Rel)"); continue }
        $h = Get-Sha (Join-Path $A $i.Rel)
        if ($h -ne (Get-Sha (Join-Path $B $i.Rel))) { $diff.Add("content differs: $($i.Rel)") }
        $lines.Add("$h|$($i.Len)|$($i.Rel)")
    }
    foreach ($k in $map.Keys) { $diff.Add("only in second: $($map[$k].Rel)") }
    $diff | Select-Object -First 10 | ForEach-Object { Write-Host $_ }
    if ($diff.Count) { throw "$($diff.Count) difference(s) found." }
    if ($Manifest) { [IO.File]::WriteAllLines($Manifest, $lines.ToArray()) }
    Write-Host 'Identical (names, sizes and SHA-256 of every file).'
}
function Test-Backup([switch]$Full) {
    $m = "$Backup.manifest.txt"
    if (-not (Test-Path -LiteralPath $m -PathType Leaf)) { throw 'The manifest of the backup is missing.' }
    $lines = [IO.File]::ReadAllLines($m)
    $inv = Get-Inventory $Backup
    $s = Get-Summary $inv
    if ("$($s.Files)|$($s.Folders)|$($s.Bytes)" -ne $lines[0]) { throw 'The backup folder no longer matches its manifest (counts or size).' }
    if (-not $Full) { return }
    $known = @{}
    foreach ($l in ($lines | Select-Object -Skip 1)) { $p = $l.Split('|', 3); $known[$p[2].ToLowerInvariant()] = $p }
    foreach ($i in $inv) {
        $p = $known[$i.Rel.ToLowerInvariant()]
        if ($null -eq $p) { throw "The backup has an entry that is not in its manifest: $($i.Rel)" }
        if (-not $i.Dir -and ($p[1] -ne "$($i.Len)" -or $p[0] -ne (Get-Sha (Join-Path $Backup $i.Rel)))) { throw "The backup changed since it was verified: $($i.Rel)" }
    }
    Write-Host 'The backup still matches its manifest.'
}
function Test-NewFolder([string]$Path) {
    if ($Path -notmatch '^[A-Za-z]:\\') { throw 'Replace the placeholder with a full path on a local drive.' }
    if (Test-Path -LiteralPath $Path) { throw 'That folder exists already. Use a new name.' }
    $parent = [IO.Path]::GetDirectoryName($Path)
    if (-not (Test-Path -LiteralPath $parent -PathType Container)) { throw 'The parent folder does not exist.' }
    foreach ($bad in $Data, $Target) {
        if (($Path + '\').StartsWith($bad + '\', [StringComparison]::OrdinalIgnoreCase)) { throw 'It must be outside the data folder.' }
    }
    if ((New-Object IO.DriveInfo([IO.Path]::GetPathRoot($Path))).DriveType -notin 'Fixed', 'Removable') { throw 'It must be on a local or removable drive.' }
    for ($d = New-Object IO.DirectoryInfo($parent); $null -ne $d; $d = $d.Parent) {
        if (Test-IsLink $d) { throw 'A folder on its path is a link or junction.' }
    }
    foreach ($v in 'OneDrive', 'OneDriveConsumer', 'OneDriveCommercial') {
        $o = [Environment]::GetEnvironmentVariable($v)
        if ($o -and ($Path + '\').StartsWith($o.TrimEnd('\') + '\', [StringComparison]::OrdinalIgnoreCase)) { throw 'It is inside OneDrive.' }
    }
}
function Copy-Tree([string]$From, [string]$To) {
    Test-NewFolder $To
    $robo = Join-Path $env:SystemRoot 'System32\robocopy.exe'
    & $robo $From $To /E /COPY:DAT /DCOPY:DAT /R:1 /W:1 /XJ /NP "/LOG:$To.robocopy.log"
    $code = $LASTEXITCODE
    Write-Host "robocopy exit code: $code (the log is next to the new folder)"
    if ($code -ne 1) { throw 'Only exit code 1 (files copied, nothing else) is accepted.' }
}
function Assert-Quiet([string[]]$AllowVars = @()) {
    if (@(Get-Process -Name $RfProcs -ErrorAction SilentlyContinue).Count) { throw 'A program of the project is running.' }
    $set = @($RfVars | Where-Object { $AllowVars -notcontains $_ -and (Test-Path -LiteralPath "Env:$_") })
    if ($set.Count) { throw "These variables are set: $($set -join ', ')." }
}
function Assert-Ready([string]$Phase, [string[]]$AllowVars = @()) {
    if (-not $global:RfBackupOk) { throw 'NOTREADY: there is no verified backup in this window. Run step 4, or the resume block of section 5. Nothing was started.' }
    Assert-Quiet $AllowVars
    Test-Backup
    $marker = (Join-Path $Target '.reforgeon-migration'), (Join-Path $LocalApp '.reforgeon-migration.lock')
    if ($Phase -eq 'before') {
        if (-not (Test-Path -LiteralPath $Data -PathType Container) -or (Test-Path -LiteralPath $Target)) { throw 'The folders are not in the state before the migration.' }
    } else {
        if ((Test-Path -LiteralPath $Data) -or -not (Test-Path -LiteralPath $Target -PathType Container)) { throw 'The migration did not happen as expected: ps2-reforge still exists, or reforgeon is missing.' }
        if (@($marker | Where-Object { Test-Path -LiteralPath $_ }).Count) { throw 'A migration marker or lock file is still there: a step is pending.' }
    }
}
function Get-Plan([string]$Root) {
    $inv = Get-Inventory $Root
    $q = [regex]::Escape($Serial)
    $known = [bool]@($inv | Where-Object { $_.Dir -and $_.Rel -eq "games\$Serial" }).Count
    $built = @($inv | Where-Object { -not $_.Dir -and $_.Rel -match "^builds\\$q\\[^\\]+\\build-manifest\.json$" } | Sort-Object Rel | ForEach-Object {
        $j = [IO.File]::ReadAllText('\\?\' + (Join-Path $Root $_.Rel)) | ConvertFrom-Json
        [pscustomobject]@{ Ok = ($j.outcome -eq 'succeeded'); InPlace = ($j.artifacts.in_place -eq $true) } })
    $okb = @($built | Where-Object { $_.Ok })
    $saves = @($inv | Where-Object { -not $_.Dir -and $_.Rel -like "games\$Serial\saves\*" }).Count
    $engines = @($inv | Where-Object { -not $_.Dir -and $_.Rel -match '^engine\\([^\\]+)\\\.reforge-prepared\.json$' } | ForEach-Object { ($_.Rel -split '\\')[1] })
    $label = if (-not $built.Count) { 'never built' } elseif (-not $okb.Count) { 'only failed builds' } elseif ($okb[-1].InPlace) { 'built in place' } else { 'built normally' }
    if ($built.Count -and -not $built[-1].Ok -and $okb.Count) { $label += ' (the last build failed)' }
    [pscustomobject]@{
        Known = $known; Label = $label; LatestOk = [bool]$okb.Count; InPlace = [bool]($okb.Count -and $okb[-1].InPlace)
        LastFailed = [bool]($built.Count -and -not $built[-1].Ok); Saves = $saves; Engines = $engines
        EnginePrepared = [bool]$engines.Count; Inv = $inv
    }
}
function Save-Out {
    $name = $args[0]; $exe = $args[1]; $rest = @($args | Select-Object -Skip 2)
    $out = @(& $exe @rest)
    if ($LASTEXITCODE -ne 0) { throw "$name failed with exit code $LASTEXITCODE" }
    [IO.File]::WriteAllLines("$Backup.base-$name.txt", [string[]]$out)
    Write-Host "$name saved ($($out.Count) lines)"
}
function Show-Diff {
    $name = $args[0]; $exe = $args[1]; $rest = @($args | Select-Object -Skip 2)
    $f = "$Backup.base-$name.txt"
    if (-not (Test-Path -LiteralPath $f)) { throw "The saved output '$name' of the old version is missing." }
    $now = @(& $exe @rest)
    if ($LASTEXITCODE -ne 0) { throw "$name failed with exit code $LASTEXITCODE" }
    $d = @(Compare-Object ([IO.File]::ReadAllLines($f)) ([string[]]$now))
    if ($d.Count) { Write-Host "$name : DIFFERENT, read it:"; $d | Format-Table -AutoSize | Out-String | Write-Host } else { Write-Host "$name : same as before" }
}
function Run-Recovery([scriptblock]$Body) {
    if ($ConfirmRecovery -ne 'GO BACK') { Write-Host 'Recovery is not part of the check. It needs $ConfirmRecovery = ''GO BACK'', typed by you after the orchestrator told you to go back.'; return }
    if (@(Get-Process -Name $RfProcs -ErrorAction SilentlyContinue).Count) { Write-Host 'STOP: a program of the project is running.' -ForegroundColor Red; return }
    try { & $Body } catch { Write-Host "STOP: $($_.Exception.Message)" -ForegroundColor Red }
}
Test-Setup
```

## 2. Look around (read only)

Nothing here changes any file. Close the launcher, every running game and every running command first, above all those of the **old** version: an old launcher that is open but idle cannot be detected, and it would create a new, empty `ps2-reforge` folder.

**Step 1: the programs and the data folder.** It checks that the three programs are plain files with the expected names, that `$New` and `$App` are in one folder, and their versions by `--version` only. `--version` is safe: both command lines handle it before any data folder is resolved or opened (`crates/reforgeon-cli/src/main.rs`, and v0.6.0's `main.rs`), and the launcher does it when `--version` is its only argument (`crates/reforgeon-app/src/main.rs`). The launcher has no console, so it is started with `Start-Process -Wait` and its output is read from a file. It then checks that no program of the project runs and that the variables that choose a data folder or the offline mode are not set (it prints only `SET` or `not set`, never a value; a launcher started from Explorer inherits the same variables). It walks the whole data folder **without following links** and stops at the first link, junction, cloud placeholder or unreadable entry. It checks the free space of the data drive (the engine preparation needs about 3 GB: the old engine folder is removed only after the new one is staged, so both exist for a while; the real peak was not measured) and checks the backup target: new, outside the data folder, not a link, not on a network drive, not in OneDrive, with enough space.

```powershell
Run-Block {
    "The two folders used: $Data and $Target"
    foreach ($p in @($Old, 'reforge.exe'), @($New, 'reforgeon.exe'), @($App, 'reforgeon-app.exe')) {
        if ($p[0] -notmatch '^[A-Za-z]:\\' -or -not (Test-Path -LiteralPath $p[0] -PathType Leaf)) { throw "Replace the placeholder: $($p[1]) must be a full path to a file." }
        $f = Get-Item -LiteralPath $p[0] -Force
        if ($f.Name -ne $p[1] -or (Test-IsLink $f)) { throw "$($p[0]) must be a plain file named $($p[1])." }
    }
    if ((Split-Path -Parent $New) -ne (Split-Path -Parent $App)) { throw 'reforgeon.exe and reforgeon-app.exe must be in the same folder.' }
    if ($NewVersion -notmatch '^\d+\.\d+\.\d+$') { throw 'Replace $NewVersion (for example 1.2.3).' }
    if ($Serial -notmatch '^[A-Z]{4}-[0-9]{5}$') { throw 'Replace $Serial (four capital letters, a hyphen, five digits).' }
    $v = @(& $Old --version)
    if ($LASTEXITCODE -ne 0 -or "$($v[0])" -ne 'reforge 0.6.0') { throw 'The old program is not version 0.6.0.' }
    $v = @(& $New --version)
    if ($LASTEXITCODE -ne 0 -or "$($v[0])" -ne "reforgeon $NewVersion") { throw 'reforgeon.exe is not the expected version.' }
    $tmp = [IO.Path]::GetTempFileName()
    $p = Start-Process -FilePath $App -ArgumentList '--version' -Wait -PassThru -NoNewWindow -RedirectStandardOutput $tmp
    $o = @([IO.File]::ReadAllLines($tmp))
    Remove-Item -LiteralPath $tmp
    if ($p.ExitCode -ne 0 -or "$($o[0])" -ne "reforgeon-app $NewVersion") { throw 'reforgeon-app.exe is not the expected version.' }
    'Versions are as expected.'
    if (@(Get-Process -Name $RfProcs -ErrorAction SilentlyContinue).Count) { throw 'A program of the project is running. Close it.' }
    foreach ($n in $RfVars) { '{0}: {1}' -f $n, $(if (Test-Path -LiteralPath "Env:$n") { 'SET' } else { 'not set' }) }
    if (@($RfVars | Where-Object { Test-Path -LiteralPath "Env:$_" }).Count) { throw 'Remove each SET variable (Remove-Item -LiteralPath Env:NAME), also from the system settings, then open a new window and start again.' }
    if (-not (Test-Path -LiteralPath $Data -PathType Container)) { throw 'The old data folder does not exist.' }
    if (Test-Path -LiteralPath $Target) { throw 'reforgeon exists already: this is not a first start.' }
    $s = Get-Summary (Get-Inventory $Data)
    '{0} files, {1} folders, {2:N0} bytes in the data folder; no link or junction in it.' -f $s.Files, $s.Folders, $s.Bytes
    $free = (New-Object IO.DriveInfo([IO.Path]::GetPathRoot($Data))).AvailableFreeSpace
    '{0:N0} bytes are free on the drive of the data folder (engine prepare wants at least 3 GB).' -f $free
    if ($free -lt 3GB) { throw 'Less than 3 GB free on the data drive.' }
    Test-NewFolder $Backup
    $free = (New-Object IO.DriveInfo([IO.Path]::GetPathRoot($Backup))).AvailableFreeSpace
    $need = [int64]($s.Bytes * 1.05) + 256MB
    '{0:N0} bytes are free on the backup drive; the backup needs about {1:N0}.' -f $free, $need
    if ($free -lt $need) { throw 'Not enough space for the backup. Stop here; free space or use another drive.' }
    if ([IO.Path]::GetPathRoot($Backup) -eq [IO.Path]::GetPathRoot($Data) -and $free -lt $need + 3GB) { throw 'The backup drive is the data drive: it must also keep 3 GB free after the backup.' }
}
```

If it stops on space, stop the whole check here, before anything is started.

**Step 2: what your data holds.** It reads the data only. It decides, from the build manifests, what kind of game this is (never built, only failed builds, built in place, built normally), counts the saves, and finds whether any engine has a preparation record. It says which later steps will run and which will be skipped, with the reason. It also looks, inside the engine folders, for what preparing, building or playing does not make: memory cards and save states (`*.ps2`, from `host/main.cpp:941` and `runtime/src/quick_keys.inc:76-89` of the pinned engine: they sit next to the card, or in the game folder or the runner's folder when a runner was started by hand without `--memcard`), recordings (`*.inputs`), `keys.ini` and `switches.txt` (`host/window.cpp:1850`, `host/main.cpp:608`), files in `states`, `reports` and `logs` folders, and any file outside the snapshot listed in the engine's own record and outside its generated folders. It does not follow links and prints only counts.

```powershell
Run-Block {
    $p = Get-Plan $Data
    if (-not $p.Known) { throw 'This game is not in the data folder: check $Serial.' }
    $global:RfPlan = $p
    "game: $($p.Label); saves: $($p.Saves) file(s); engine folders with a record: $($p.Engines.Count)"
    if ($p.LatestOk -and $p.EnginePrepared) { 'step 3 run: yes' } else { 'step 3 run: skipped, because there is no successful build or no prepared engine' }
    if ($p.Saves -gt 0) { 'saves: compared in step 7' } else { 'saves: none, so the saves part of the TASK-567 acceptance is not applicable' }
    if ($p.EnginePrepared) { 'steps 9, 10, 12: yes' } else { 'steps 9 to 12: skipped, because no engine had a preparation record: the engine reset is not tested on real data' }
    if ($p.EnginePrepared -and $p.LatestOk -and -not $p.InPlace) { 'step 11: yes' } elseif ($p.EnginePrepared -and -not $p.LatestOk) { 'step 11: skipped, because there is no successful build' } elseif ($p.EnginePrepared) { 'step 11: skipped, because the build is in place (its runner is removed by the preparation, by design)' }
    if ($p.EnginePrepared -and -not ($p.LatestOk -and -not $p.LastFailed)) { 'step 12: its result is recorded only: the game had no working build before' }
    $generated = 'tools', 'build', 'downloads', 'third_party', 'generated', 'games', 'Microsoft'
    $own = '.reforge-prepared.json', '.reforge-prepared.json.tmp', '.reforge-drifted', '.reforge-prepared.json.before-migration'
    $count = [ordered]@{ 'memory cards or save states (*.ps2)' = 0; 'input recordings (*.inputs)' = 0; 'key or switch files (keys.ini, switches.txt)' = 0; 'files in a states, reports or logs folder' = 0; 'other files outside the engine snapshot and its generated folders' = 0 }
    $engines = @($p.Inv | Where-Object { $_.Dir -and $_.Rel -match '^engine\\[^\\]+$' })
    foreach ($eng in $engines) {
        $set = New-Object Collections.Generic.HashSet[string]([StringComparer]::OrdinalIgnoreCase)
        $recFile = '\\?\' + (Join-Path $Data ($eng.Rel + '\.reforge-prepared.json'))
        $hasRecord = [IO.File]::Exists($recFile)
        if ($hasRecord) {
            $rec = [IO.File]::ReadAllText($recFile) | ConvertFrom-Json
            foreach ($t in $rec.snapshot.tree) { [void]$set.Add(($t.path -replace '/', '\')) }
        }
        $pre = $eng.Rel + '\'
        foreach ($f in $p.Inv) {
            if ($f.Dir -or -not $f.Rel.StartsWith($pre, [StringComparison]::OrdinalIgnoreCase)) { continue }
            $rel = $f.Rel.Substring($pre.Length)
            $name = [IO.Path]::GetFileName($rel)
            if ($own -contains $name -and $rel -eq $name) { continue }
            if ($set.Contains($rel)) { continue }
            if ($name -like '*.ps2') { $count['memory cards or save states (*.ps2)']++ }
            elseif ($name -like '*.inputs') { $count['input recordings (*.inputs)']++ }
            elseif ($name -in 'keys.ini', 'switches.txt') { $count['key or switch files (keys.ini, switches.txt)']++ }
            elseif ($rel -match '(^|\\)(states|reports|logs)\\') { $count['files in a states, reports or logs folder']++ }
            elseif ($hasRecord -and ($generated -notcontains ($rel -split '\\')[0])) { $count['other files outside the engine snapshot and its generated folders']++ }
        }
    }
    "engine folders: $($engines.Count)"
    $count.GetEnumerator() | ForEach-Object { '{0}: {1}' -f $_.Key, $_.Value }
    $inPlace = @($p.Inv | Where-Object { -not $_.Dir -and $_.Rel -match '^builds\\[^\\]+\\[^\\]+\\build-manifest\.json$' } | Where-Object { [IO.File]::ReadAllText('\\?\' + (Join-Path $Data $_.Rel)) -match '"in_place"\s*:\s*true' })
    "builds made in place (all games): $($inPlace.Count)"
    Write-Host 'A result of 0 only means that none of these names were found. It does not prove that no file of yours is in the engine folder.'
    if (($count.Values | Measure-Object -Sum).Sum -gt 0) { throw 'Stop. Report only the kinds and the numbers above (no names, paths or contents).' }
}
```

If it stops on the engine files, report only the kinds and numbers, and wait. Do not delete or move anything. A result of 0 is not a proof that nothing of yours is there: the check knows only these names.

## 3. Use the old version once (this writes)

What the commands return depends on your data (evidence: v0.6.0 `engine_service.rs` `engine()`, `run.rs` and `error.rs`; in the new version the default of `engine.commit` in `settings.rs` and `require_prepared` in `build.rs` and `run.rs`):

| State of your data | Version 0.6.0 | New version, before `engine prepare` |
| --- | --- | --- |
| `engine.commit` never set | `engine status`, `build` and `run` (with a build): exit 20, `RF-ENGINE-008`; `run` without a successful build: exit 22, `RF-LIB-004` (checked first) | The pinned commit is the default: `engine status` says `not-prepared`; `build` and `verify`: exit 20, `RF-ENGINE-001` |
| Engine chosen, never prepared | `engine status` says `not-prepared`; `build`, `run`: exit 20, `RF-ENGINE-001` | The same |
| Engine prepared | `engine status` says `prepared`; `run` works with a successful build, exit 22 `RF-LIB-004` without one | `partial` after the migration; `verify` and `build`: exit 20, `RF-ENGINE-001` |

So a data folder with no engine, no build and no saves is a valid state: the file skips what cannot be done, and the check then proves only the library and settings part (the sign-off says so).

**Step 3.** These commands run the old version on the real data. They write small things (a probe file, clean-up of stale temporary files, recovery of interrupted jobs; `crates/reforge-core/src/core.rs` of v0.6.0, `open`) and, for `run`, saves. They are what you do every day, so they come before the backup: the backup then holds the state that the migration will see, and nothing else runs between the backup and the migration. The block:

- asks the old version for its engine state. A data folder that never set `engine.commit` answers exit code 20 with code `RF-ENGINE-008` ("no engine commit is configured"; v0.6.0 `engine_service.rs`, `engine()`): that is a valid starting state, and only exactly that code is accepted as "no engine chosen". Any other failure stops the check;
- runs the game only when it has a successful build and an engine was prepared (`run` of v0.6.0 gives `RF-LIB-004`, exit 22, without a build, and `RF-ENGINE-008` or `RF-ENGINE-001`, exit 20, without a chosen or prepared engine). A normal run also makes a backup of its saves first, so choose a game whose saves you accept to change. The window opens: write down whether the game started, then close it;
- saves the old output of `library list`, `config list` and (if the game has saves) `saves list`, in files next to the backup folder, outside it, so that they survive a closed window.

```powershell
Run-Block {
    $p = $global:RfPlan
    if (-not $p) { throw 'Run step 2 first.' }
    Assert-Quiet
    $r = Rj 0, 20 $Old engine status
    if ($r.Code -eq 20) {
        if ($r.ErrorCode -ne 'RF-ENGINE-008') { throw 'engine status failed with a code other than RF-ENGINE-008.' }
        'No engine is chosen in this data folder (RF-ENGINE-008). That is a valid state of version 0.6.0.'
    }
    if ($p.LatestOk -and $p.EnginePrepared) {
        Rf 0 $Old run $Serial
        'Write down whether the game started, then close the game window.'
    } else { 'run skipped: no successful build or no prepared engine.' }
    Save-Out 'library' $Old library list
    Save-Out 'config' $Old config list
    if ($p.Saves -gt 0) { Save-Out 'saves' $Old saves list $Serial } else { 'saves: none in the data, nothing saved' }
}
```

## 4. Backup and check

**Step 4.** Needs steps 1 to 3 passed and no program running. The copy uses `robocopy` from the system folder with `/E` (everything, including empty and hidden folders), `/COPY:DAT /DCOPY:DAT`, `/XJ` (no junction is followed; step 1 found none) and one retry. It never uses `/MIR`, `/PURGE` or `/MOVE`, so nothing is deleted or moved, in the source or in the target. Its log and the manifest of the verified backup are written next to the new folder, not inside it.

`robocopy` exit codes are bit flags: 1 files were copied; 2 extra files or folders in the target; 4 mismatches; 8 some files could not be copied; 16 a serious error. Codes 8 and above are failures. This file accepts **only 1** for a new, empty target: 0 would mean that nothing was copied, and 2 to 7 mean that something is not as expected.

The exit code is not trusted alone. The check then compares both trees: the number of folders and files, the total size, every name, every size and the SHA-256 of every file, reading both sides completely (minutes for several GB). It proves that the backup is byte-identical to the live data at that time, and writes the manifest. It does not compare file ownership and security settings, alternate data streams, creation times or folder times, and it cannot see a change made after it ran: the migration block repeats the comparison.

```powershell
Run-Block {
    if (-not $global:RfPlan) { throw 'Run steps 1 to 3 first.' }
    Assert-Quiet
    Test-NewFolder $Backup
    $global:RfBackupStarted = $true
    Copy-Tree $Data $Backup
    Compare-Tree $Data $Backup -Manifest "$Backup.manifest.txt"
    Test-Backup
    $global:RfPlan = Get-Plan $Backup
    $global:RfBackupOk = $true
    'The backup is a complete, byte-identical copy of the data folder as of now.'
}
```

If it stops, the target folder may be incomplete: do not use it and do not delete it. Open a new window, paste the set-up again with another `$Backup`, and start from step 1 (a recorded stop file belongs to the old name). No later block runs without `The backup is a complete, byte-identical copy`.

A restore test of the backup is not needed: a byte-identical backup is the data, and a second full copy would test only the file system. The restore procedure of section 9 verifies its own copy the same way.

Close every program. Do not start any program of the project until step 5, except the commands named in the steps.

## 5. The migration and what follows

The migration happens at step 5, in one block: it checks the safe state and starts the new program without a gap. A block that stops does not start it.

**Resume (only if you closed the window).** Paste the set-up of section 1 again, then this block. It refuses if a stop was recorded. It checks the backup against its manifest, reads the state of the folders, repeats the full comparison if the migration has not happened yet, and sets the verified flag itself. The old outputs of step 3 are read from their files.

```powershell
Run-Block {
    if (Test-Path -LiteralPath "$Backup.STOP.txt") { throw 'A stop was recorded for this check. Report it; do not go on.' }
    Assert-Quiet
    Test-Backup -Full
    if ((Test-Path -LiteralPath $Data -PathType Container) -and -not (Test-Path -LiteralPath $Target)) {
        Compare-Tree $Data $Backup
        $phase = 'before'
    } elseif ((Test-Path -LiteralPath $Target -PathType Container) -and -not (Test-Path -LiteralPath $Data)) {
        $phase = 'after'
    } else { throw 'The two folders are in a state that this file does not expect.' }
    $global:RfPlan = Get-Plan $Backup
    $global:RfBackupStarted = $true
    $global:RfBackupOk = $true
    "Resumed: the data is in the state '$phase the migration'; the backup is verified."
}
```

**Step 5: migrate.** It requires the verified backup, no program running, no variable set, `ps2-reforge` present and `reforgeon` absent, and the full comparison of the data with the backup; then it runs `reforgeon library list`, which migrates. It stops unless the exit code is 0, the old folder is gone, the new one exists and no marker or lock file is left. On the real data it prints one line on stderr: the data directory was renamed to reforgeon (nothing was copied or deleted); if an engine was prepared before, the line goes on to say that the engine must be prepared again and that games built before may have to be built again. A line that begins with `warning:` means the migration did not happen; the block stops (section 8).

```powershell
Run-Block {
    Assert-Ready 'before'
    Compare-Tree $Data $Backup
    Rf 0 $New library list
    Assert-Ready 'after'
    'The migration happened: ps2-reforge is gone, reforgeon exists, no marker or lock file is left.'
}
```

**Step 6: look at the result.** The old folder is gone, the new one is there, no marker or lock file is left, every engine that had a record has it set aside (hidden file `.reforge-prepared.json.before-migration`), and the saves, the disc copies, the downloads and the builds are identical to the backup.

```powershell
Run-Block {
    Assert-Ready 'after'
    foreach ($n in $global:RfPlan.Engines) {
        $dir = Join-Path (Join-Path $Target 'engine') $n
        $rec = Test-Path -LiteralPath (Join-Path $dir '.reforge-prepared.json')
        $aside = Test-Path -LiteralPath (Join-Path $dir '.reforge-prepared.json.before-migration')
        '{0}: record present = {1}; record set aside = {2}' -f $n, $rec, $aside
        if ($rec -or -not $aside) { throw 'The record of this engine was not set aside.' }
    }
    "engines that had a record: $($global:RfPlan.Engines.Count)"
    Compare-Tree $Backup $Target -Only 'games\*\saves\*', 'cache\disc\*', 'cache\downloads\*', 'builds\*'
}
```

**Step 7: same as before.** `library`, `config` and `saves` print `same as before`. If one is `DIFFERENT`, read the difference: a changed layout of the output is not a failure; a missing game, setting or save is.

```powershell
Run-Block {
    Assert-Ready 'after'
    Show-Diff 'library' $New library list
    Show-Diff 'config' $New config list
    if (Test-Path -LiteralPath "$Backup.base-saves.txt") { Show-Diff 'saves' $New saves list $Serial } else { 'saves: none were saved in step 3, not applicable' }
}
```

**Step 8: doctor.** No failure; no check named `legacy-data-dir` (it appears only when both folders exist).

```powershell
Run-Block {
    Assert-Ready 'after'
    Rf 0 $New doctor
}
```

## 6. The engine

These steps run only if an engine had a preparation record in the backup; otherwise each says why it was skipped. The new version's `engine prepare` downloads only if `network.allow_toolchain_download` is `true` (the default) and no offline switch is on; it needs no network when all 10 archives (360,947,417 bytes) are in `cache\downloads`, each checked against its hash. If an archive is missing and downloads are off or offline, it stops with exit code 50 (`RF-NET-001`, hint "Run without --offline, or prepare the engine on a connected machine.") and the engine folder is not touched. The pin record shows about 6 minutes with the download. If you do not want to download now, the check is **incomplete**: report that, and sign it as not done. If downloads are off in your settings (step 10 says so), and you do want to download, this block changes your real setting `network.allow_toolchain_download`; do it only on purpose:

```powershell
Run-Block { Assert-Ready 'after'; Rf 0 $New config set network.allow_toolchain_download true }
```

**Step 9: the engine is refused.** `engine status` says `partial`; `engine verify` and `build` refuse with exit code 20 and code `RF-ENGINE-001`. This is expected: a record that is set aside means not prepared.

```powershell
Run-Block {
    Assert-Ready 'after'
    if (-not $global:RfPlan.EnginePrepared) { 'skipped: no engine had a record, so there is no engine reset to look at.'; return }
    $r = Rj 0 $New engine status
    if ($r.Data.state -ne 'partial') { throw "engine status says '$($r.Data.state)', expected 'partial'." }
    $r = Rj 20 $New engine verify
    if ($r.ErrorCode -ne 'RF-ENGINE-001') { throw 'engine verify was refused with another code.' }
    $r = Rj 20 $New build $Serial
    if ($r.ErrorCode -ne 'RF-ENGINE-001') { throw 'build was refused with another code.' }
    'The engine is refused everywhere, as expected.'
}
```

**Step 10: prepare again.** Type `$Offline = $true` first if you want to forbid any download (then exit code 50 means "incomplete", and you run it again after `$Offline = $false`); without it, downloads are allowed.

```powershell
Run-Block {
    $off = [bool]$Offline
    Assert-Ready 'after'
    if (-not $global:RfPlan.EnginePrepared) { 'skipped: no engine had a record.'; return }
    $o = @(& $New config get network.allow_toolchain_download)
    if ($LASTEXITCODE -ne 0 -or ($o -join ' ') -notmatch '\btrue\b') { throw 'NOTREADY: downloads are off (or the setting cannot be read), so the engine cannot be prepared now. Turn the setting on (see above) or this check is incomplete.' }
    $a = @('engine', 'prepare'); if ($off) { $a = @('--offline') + $a }
    Rf @(0, 50) $New @a
    if ($LASTEXITCODE -eq 50) {
        'No download was possible and the archives are not all in the cache. The engine folder was not touched. Fix the network (or leave $Offline off) and paste this block again. The check is incomplete until the engine is prepared.'
        return
    }
    $r = Rj 0 $New engine status
    if ($r.Data.state -ne 'prepared') { throw "engine status says '$($r.Data.state)' after prepare." }
    $r = Rj 0 $New engine verify
    if ($r.Data.ok -ne $true) { throw 'engine verify did not say ok.' }
    'The engine is prepared again and verifies.'
}
```

**Step 11: a game built before still starts.** This runs the build made **before** the migration (do not build first). It writes saves, which are lost if you restore the backup (section 9). A game built in place lost its runner when the engine folder was replaced: that is expected, not a failure, and it is skipped.

```powershell
Run-Block {
    Assert-Ready 'after'
    $p = $global:RfPlan
    if (-not ($p.EnginePrepared -and $p.LatestOk)) { 'skipped: no successful build or no prepared engine before.'; return }
    if ($p.InPlace) { 'skipped: the old build was made in place; its runner was in the engine folder that prepare replaced (expected, not a failure).'; return }
    $r = Rj 0 $New engine status
    if ($r.Data.state -ne 'prepared') { 'skipped: the engine is not prepared again (step 10), so the check is incomplete.'; return }
    Rf 0 $New run $Serial
    'Write down whether the game started, then close the game window.'
}
```

**Step 12: a new build.** It must really start, not be refused because of the engine. If the game had a successful last build with the old version, a failure here shows a problem and stops the check. If it never built, or only failed builds, a failure is recorded (code and stage), and does **not** decide the check; only a refusal because of the engine (`RF-ENGINE-001` or `RF-ENGINE-008`) stops it.

```powershell
Run-Block {
    Assert-Ready 'after'
    $p = $global:RfPlan
    if (-not $p.EnginePrepared) { 'skipped: no engine had a record.'; return }
    $r = Rj 0 $New engine status
    if ($r.Data.state -ne 'prepared') { 'skipped: the engine is not prepared again (step 10), so the check is incomplete.'; return }
    $decisive = $p.LatestOk -and -not $p.LastFailed
    $r = Rj (0..255) $New build $Serial
    $code = "$($r.ErrorCode)"
    if ($code -in 'RF-ENGINE-001', 'RF-ENGINE-008') { throw "The build was refused because of the engine ($code): this is a failure of the check." }
    if ($r.Code -eq 0) { 'The new build worked.' }
    elseif ($decisive) { throw "The build failed with exit code $($r.Code) ($code), although the game built before: this is a failure of the check." }
    else { "The build failed with exit code $($r.Code) ($code). The game had no working build before, so this is recorded only (write down the code and the stage), and it does not decide the check." }
}
```

## 7. The rest

**Step 13: the launcher.** Only after steps 5 to 8 passed. It starts `reforgeon-app.exe` and waits until you close it. Look: the library shows the same games, the settings screen shows the same values, and the engine screen shows what `engine status` showed (this release has no Prepare button, which is why the engine is prepared from the command line).

```powershell
Run-Block {
    Assert-Ready 'after'
    $p = Start-Process -FilePath $App -Wait -PassThru
    "launcher exit code: $($p.ExitCode)"
    if ($p.ExitCode -ne 0) { throw 'The launcher ended with an error.' }
}
```

**Step 14: the old offline variable.** It sets `REFORGE_OFFLINE` for this one command and removes it afterwards, also when the command fails. One warning on stderr names the old variable and the new one; the command still works.

```powershell
Run-Block {
    Assert-Ready 'after' -AllowVars 'REFORGE_OFFLINE'
    $env:REFORGE_OFFLINE = '1'
    try { Rf 0 $New library list } finally { Remove-Item -LiteralPath Env:REFORGE_OFFLINE -ErrorAction SilentlyContinue }
    if (Test-Path -LiteralPath Env:REFORGE_OFFLINE) { throw 'The variable is still set.' }
}
```

**Step 15: an explicit folder is never migrated.** It needs no real data. It makes a new temporary folder with one empty folder named `ps2-reforge` and runs the command with `--data-dir` pointing to a `reforgeon` folder beside it that does not exist yet. Without the rule, the program would rename the empty `ps2-reforge` to `reforgeon`. (If both folders existed, nothing could be renamed whatever the rule, so that setup would prove nothing.) The temporary folder can be deleted by hand afterwards.

```powershell
Run-Block {
    Assert-Ready 'after'
    $tmp = Join-Path ([IO.Path]::GetTempPath()) ('rf-check-' + [guid]::NewGuid().ToString('N'))
    $legacy = Join-Path $tmp 'ps2-reforge'
    $fresh = Join-Path $tmp 'reforgeon'
    foreach ($x in $legacy, $fresh) { if ($x -eq $Data -or $x -eq $Target) { throw 'That is the default folder.' } }
    $null = New-Item -ItemType Directory -Path $legacy
    Rf 0 $New --data-dir $fresh library list
    if (-not (Test-Path -LiteralPath $legacy -PathType Container)) { throw 'The empty ps2-reforge folder was renamed: an explicit folder must not migrate.' }
    if (@(Get-ChildItem -LiteralPath $legacy -Force).Count) { throw 'The empty ps2-reforge folder was changed.' }
    if (-not (Test-Path -LiteralPath $fresh -PathType Container)) { throw 'The explicit folder was not used.' }
    'The explicit folder was used and the empty ps2-reforge next to it was left alone.'
}
```

## 8. If the migration stops, or something is missing

Stop the check and report. The other steps expect a finished migration; do not go on, do not delete anything, and keep the output (only kinds and numbers go into a report). The backup and the migrated folder together hold everything that was there before the migration, the engine included; what the new version wrote after it (builds, saves, library changes) is only in the migrated folder.

The migration refuses to rename when it cannot be sure that no engine would still count as prepared, or when the old folder is a link, is in use, or cannot be written. You see one line on stderr (or in the launcher's start message) that begins with `warning:` and ends with "the old directory keeps being used". While the old folder keeps being used, the new version works on it as before, so nothing is lost; the engine is not changed.

| Reason in the line | Meaning | What to do |
| --- | --- | --- |
| an engine folder in the old data directory is a link or cannot be read, so nothing was renamed | A link, a junction, a cloud placeholder or an unreadable entry in the engine area | Close every program. Run `Run-Block { $null = Get-Inventory $Data }` (it only reads) to see the first one. If you made the link yourself (for example to keep the engine on another drive), undo it the way you made it and start again from step 1 in a new window and with a new backup folder; otherwise report which kind of entry it is |
| another program is using the old data directory | Something is open on it | Close every program, above all the old version, and start again in a new window with a new backup folder |
| the old data directory is a link, or the new name is a link | A link in the way | Report it |
| the old data directory cannot be written, or could not be renamed | Permissions, or another program holds a file | Close every program and start again; if it repeats, report it |

## 9. Going back (not part of the check)

Everything here is outside the check. It needs `$ConfirmRecovery = 'GO BACK'`, which you type yourself after the orchestrator told you to go back; without it each block only prints a refusal. Pasting a recovery block can never be a way to go on with the check: they ignore the stop flag on purpose, and each one demands that no program of the project runs, that the backup still matches its manifest completely, and that the folders are in the state the block expects. Each block refuses if it was already done, checks the folder for links before it renames anything, and never overwrites anything.

| Change | Undone by | Note |
| --- | --- | --- |
| The rename of the folder | Block R1 | Keeps everything the new version wrote since |
| The paths stored in the library and in the settings | Not by itself | Only paths that point into the data folder are rewritten (an image kept inside it, a library folder inside it); the usual case has none |
| The record of each engine | Block R2, per engine folder | Only while the engine folder is unchanged (below) |
| `engine prepare` | Not undone | It replaced the engine folder. Downloads, saves, the library and the builds are outside it; the backup still holds the old engine |
| Games already built | Untouched | Their folders are in `builds\`, outside the engine folder |

What the new version adds after the migration: the changes of every start (a probe file, logs, job and lock files, game states in the library), new builds, new saves and save backups from a run, and a new engine. The old version reads the same record files (schema version 1 for the library); this was not tried on real data. A `.bak` copy of a file appears only when a damaged file is recovered.

```powershell
$ConfirmRecovery = ''
```

**R1: rename the folder back.** It keeps everything.

```powershell
Run-Recovery {
    Test-Backup -Full
    if (Test-Path -LiteralPath $Data) { throw 'ps2-reforge exists: this was done already, or something else is there. Do not go on.' }
    if (-not (Test-Path -LiteralPath $Target -PathType Container)) { throw 'reforgeon does not exist.' }
    $null = Get-Inventory $Target
    Rename-Item -LiteralPath $Target -NewName 'ps2-reforge'
    'Renamed reforgeon back to ps2-reforge.'
}
```

**R2: the engine records, one engine folder at a time.** For each folder it decides alone, from what is there: if the set-aside record is there, no current record exists, and the folder is identical to the backup's engine folder (ignoring the record files), the old record is renamed back, and the old engine is valid as it was because its tools name `ps2-reforge` again. If a current record exists and is not the backup's record, the new version prepared that engine again: that record is renamed aside as `.reforge-prepared.json.new-version` (never deleted), and you run `Rf 0 $Old engine prepare` for it; the old version would otherwise call it prepared while its tools name `reforgeon`, and a build would fail. A folder that differs without a new record, or cannot be compared (a locked or missing file, a link), is **not** changed and is reported. The table at the end shows what was done and what was not, for every folder.

```powershell
Run-Recovery {
    Test-Backup -Full
    if (Test-Path -LiteralPath $Target) { throw 'reforgeon exists: run R1 first.' }
    if (-not (Test-Path -LiteralPath $Data -PathType Container)) { throw 'ps2-reforge does not exist.' }
    $null = Get-Inventory $Data
    $rows = New-Object Collections.Generic.List[string]; $bad = 0
    foreach ($d in @(Get-ChildItem -LiteralPath (Join-Path $Data 'engine') -Directory -Force)) {
        $n = $d.Name
        try {
            $rec = Join-Path $d.FullName '.reforge-prepared.json'
            $aside = $rec + '.before-migration'
            $bk = Join-Path (Join-Path $Backup 'engine') $n
            $bkRec = Join-Path $bk '.reforge-prepared.json'
            $hasRec = Test-Path -LiteralPath $rec -PathType Leaf
            $hasAside = Test-Path -LiteralPath $aside -PathType Leaf
            if (-not (Test-Path -LiteralPath $bk -PathType Container)) { $rows.Add("${n}: not in the backup (made later): left alone"); continue }
            if ($hasRec) {
                if ((Test-Path -LiteralPath $bkRec -PathType Leaf) -and (Get-Sha $rec) -eq (Get-Sha $bkRec)) { $rows.Add("${n}: the old record is already in place: nothing done"); continue }
                Rename-Item -LiteralPath $rec -NewName '.reforge-prepared.json.new-version'
                $rows.Add("${n}: the record of the new version was set aside (.new-version): prepare this engine with the old version")
            } elseif ($hasAside) {
                try { Compare-Tree $bk $d.FullName -Skip '.reforge-prepared.json*' }
                catch {
                    $kind = if ($_.Exception.Message -like '*difference(s) found*') { 'differs from the backup, and no new record proves why' } else { 'could not be compared' }
                    $rows.Add("${n}: ${kind}: NOT changed, report it"); $bad++; continue
                }
                Rename-Item -LiteralPath $aside -NewName '.reforge-prepared.json'
                $rows.Add("${n}: identical to the backup: the old record was put back")
            } else { $rows.Add("${n}: no record and no set-aside file: NOT changed, report it"); $bad++ }
        } catch { $rows.Add("${n}: error ($($_.Exception.Message)): see the state with the other rows, report it"); $bad++ }
    }
    $rows | ForEach-Object { Write-Host $_ }
    if ($bad) { throw "$bad engine folder(s) need a report. The others were handled as listed." }
}
```

Games built with the new version are in `builds\`. Their runner may hold the compiler path of `reforgeon`; it then looks for the compiler on the `PATH` that the old version gives it, so they should run, but this was not checked on real data. If one does not run, build it again.

**R3: restore the backup instead.** This loses everything made after the backup: the saves and builds of the new version, the changes of the library. Use it only if the data is damaged. Never restore on top of existing data. R3a makes a new folder from the backup next to the data and verifies it; R3b sets the current folder aside under another name and renames the restored one. Both folders stay. Delete nothing. The restored folder is in the state before the migration: the next start of the new version migrates it again.

```powershell
Run-Recovery {
    $Restore = Join-Path $LocalApp 'ps2-reforge-restored'
    Test-Backup -Full
    Copy-Tree $Backup $Restore
    Compare-Tree $Backup $Restore
    'The restored copy is ready and identical. Nothing else was changed.'
}
```

```powershell
Run-Recovery {
    $Restore = Join-Path $LocalApp 'ps2-reforge-restored'
    Test-Backup -Full
    Compare-Tree $Backup $Restore
    $current = @($Data, $Target | Where-Object { Test-Path -LiteralPath $_ })
    if ($current.Count -ne 1) { throw 'Exactly one of ps2-reforge and reforgeon must exist.' }
    $aside = $current[0] + '-set-aside'
    if (Test-Path -LiteralPath $aside) { throw 'The set-aside name is taken already: this was done, or something else is there.' }
    if ($current[0] -ne $Data -and (Test-Path -LiteralPath $Data)) { throw 'ps2-reforge exists.' }
    $null = Get-Inventory $current[0]
    Rename-Item -LiteralPath $current[0] -NewName ([IO.Path]::GetFileName($aside))
    try { Rename-Item -LiteralPath $Restore -NewName 'ps2-reforge' }
    catch {
        Write-Host "STATE: the current folder is now named $aside. The restored copy is still named ps2-reforge-restored. Nothing was deleted." -ForegroundColor Yellow
        Write-Host "To finish: rename ps2-reforge-restored to ps2-reforge. To undo: rename $aside back to its old name. Report it." -ForegroundColor Yellow
        throw
    }
    "Done: the restored copy is ps2-reforge; the previous folder is kept as $aside."
}
```

## 10. Sign-off

A skipped item is signed as "not applicable, because ..." with the reason that step 2 printed. A real prepared engine that was never tested, or an incomplete engine step, must be written here as untested.

| Item | Result | Date | Signed |
| --- | --- | --- | --- |
| Steps 1 to 4: read-only checks, old version, backup verified | | | |
| Steps 5 to 8: migration, library, settings, saves (the TASK-567 acceptance); saves "not applicable" if the game has none | | | |
| Steps 9 to 12: engine refused, prepared again, old build starts, new build (not applicable if no engine was prepared; "incomplete" if you did not prepare) | | | |
| Step 13: launcher | | | |
| Steps 14 and 15: offline variable, explicit folder | | | |
| A real prepared engine was tested: yes or no | | | |
| Nothing missing after the migration | | | |

References: [ADR-0019](../adrs/0019-technical-identifiers.md), [EPIC-028](../plans/028-rename-to-reforgeon.md), [SDD-040 section 4.1](../sdds/040-core.md).
