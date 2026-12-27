# Recompiles this program. Needs only clang 19 or newer (set $env:CLANG if it
# is not on the PATH). Unchanged modules are not compiled again.
#
# usage: build.cmd [-o OUTPUT] [-j JOBS] [CLANG_FLAGS...]
#
# The flags follow the default -O2 when compiling and linking, so -O3 replaces
# it and -g adds to it. Prefer build.cmd: when this file is called directly,
# PowerShell splits unquoted flags at some characters, such as "." and ",".
$ErrorActionPreference = "Stop"
$output = "$PSScriptRoot\@OUTPUT@"
$jobs = [Math]::Max(1, [int]($env:NUMBER_OF_PROCESSORS / 2))
$flags = @("-O2"@FIXED@)
for ($i = 0; $i -lt $args.Count; $i++) {
    # Case matters: -O is an optimisation flag.
    if ($args[$i] -cin "-o", "-j") {
        if ($i + 1 -ge $args.Count) { throw "$($args[$i]) needs a value" }
        if ($args[$i] -ceq "-o") { $output = $args[++$i] } else { $jobs = [Math]::Max(1, [int]$args[++$i]) }
    } else { $flags += [string]$args[$i] }
}
$clang = if ($env:CLANG) { $env:CLANG } else { "clang" }
$root = $PSScriptRoot
$runtime = "$root\runtime\@RUNTIME@"
if (-not (Test-Path -LiteralPath $runtime)) { throw "missing $runtime" }

function Quote([string]$s) { '"' + $s + '"' }

# Each set of flags has its own objects. A response file passes the flags on
# without the shell interpreting them.
$text = ($flags | ForEach-Object { (Quote ($_ -replace '([\\"])', '\$1')) + "`n" }) -join ""
$hash = [Security.Cryptography.SHA256]::Create().ComputeHash([Text.Encoding]::UTF8.GetBytes($text))
$obj = "$root\obj\" + [BitConverter]::ToString($hash, 0, 6).Replace("-", "").ToLower()
New-Item -ItemType Directory -Force $obj | Out-Null
$rsp = "$obj\flags.rsp"
[IO.File]::WriteAllText($rsp, $text)

$sources = @(Get-Item -LiteralPath "$root\main.ll"@DATA@) + @(Get-ChildItem -LiteralPath "$root\code" -Filter *.ll)
$objects = @()
$script:running = @()
$script:failed = $false
function Wait-One {
    $done = @($script:running | Where-Object { $_.HasExited })
    if ($done.Count -eq 0) { Start-Sleep -Milliseconds 20; return }
    foreach ($p in $done) {
        $script:finished++
        if ($p.ExitCode -ne 0) { $script:failed = $true; Write-Host "  failed $($p.Source)" }
        else { Write-Host "  [$script:finished/$($pending.Count)] compiled $($p.Source)" }
    }
    $script:running = @($script:running | Where-Object { $done -notcontains $_ })
}
$pending = @()
foreach ($s in $sources) {
    $o = "$obj\$($s.BaseName).o"
    $objects += $o
    # The data file has further inputs, so always rebuild it.
    if ($s.Extension -eq ".ll" -and (Test-Path -LiteralPath $o) -and (Get-Item -LiteralPath $o).LastWriteTime -gt $s.LastWriteTime) { continue }
    $pending += $s
}
$script:finished = 0
Write-Host "compiling $($pending.Count) of $($sources.Count) modules, $jobs at a time"
foreach ($s in $pending) {
    $o = "$obj\$($s.BaseName).o"
    while ($script:running.Count -ge $jobs) { Wait-One }
    if ($script:failed) { break }
    $fixed = if ($s.Extension -eq ".c") { "-std=c23" } else { "-Wno-override-module" }
    # Compile to a temporary name, so an interrupted build leaves no bad object.
    $line = "/d /s /c `"$(Quote $clang) $(Quote "@$rsp") $fixed -Wno-unused-command-line-argument -c $(Quote $s.FullName) -o $(Quote "$o.tmp") && move /y $(Quote "$o.tmp") $(Quote $o) >nul`""
    $p = Start-Process -FilePath $env:ComSpec -ArgumentList $line -NoNewWindow -PassThru
    $null = $p.Handle # keeps the exit code available
    $p | Add-Member -NotePropertyName Source -NotePropertyValue $s.Name
    $script:running += $p
}
while ($script:running.Count) { Wait-One }
if ($script:failed) { Write-Host "compilation failed"; exit 1 }

# A response file avoids the command line length limit.
$list = "$obj\link.rsp"
[IO.File]::WriteAllLines($list, [string[]]@($objects + $runtime | ForEach-Object { Quote ($_ -replace '\\', '/') }))
Write-Host "linking"
@LINK@
if ($LASTEXITCODE -ne 0) { Write-Host "linking failed"; exit 1 }
Write-Host "built $output"
