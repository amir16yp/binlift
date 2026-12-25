# Recompiles this program. Needs only clang 19 or newer (set $env:CLANG if it
# is not on the PATH). Unchanged modules are not compiled again.
param(
    [string]$Output = "$PSScriptRoot\@NAME@.exe",
    [string]$Opt = "2",
    [int]$Jobs = [Math]::Max(1, [int]($env:NUMBER_OF_PROCESSORS / 2))
)
$ErrorActionPreference = "Stop"
$clang = if ($env:CLANG) { $env:CLANG } else { "clang" }
$root = $PSScriptRoot
$runtime = "$root\runtime\@RUNTIME@"
if (-not (Test-Path -LiteralPath $runtime)) { throw "missing $runtime" }

$obj = "$root\obj\O$Opt"
New-Item -ItemType Directory -Force $obj | Out-Null

function Quote([string]$s) { '"' + $s + '"' }

$sources = @(Get-Item -LiteralPath "$root\main.ll", "$root\data.c") + @(Get-ChildItem -LiteralPath "$root\code" -Filter *.ll)
$objects = @()
$script:running = @()
$script:failed = $false
function Wait-One {
    $done = @($script:running | Where-Object { $_.HasExited })
    if ($done.Count -eq 0) { Start-Sleep -Milliseconds 20; return }
    foreach ($p in $done) { if ($p.ExitCode -ne 0) { $script:failed = $true } }
    $script:running = @($script:running | Where-Object { $done -notcontains $_ })
}
foreach ($s in $sources) {
    $o = "$obj\$($s.BaseName).o"
    $objects += $o
    # The data file has further inputs, so always rebuild it.
    if ($s.Extension -eq ".ll" -and (Test-Path -LiteralPath $o) -and (Get-Item -LiteralPath $o).LastWriteTime -gt $s.LastWriteTime) { continue }
    while ($script:running.Count -ge $Jobs) { Wait-One }
    if ($script:failed) { break }
    $flags = if ($s.Extension -eq ".c") { "-std=c23" } else { "-Wno-override-module" }
    # Compile to a temporary name, so an interrupted build leaves no bad object.
    $line = "/d /s /c `"$(Quote $clang) -O$Opt $flags -c $(Quote $s.FullName) -o $(Quote "$o.tmp") && move /y $(Quote "$o.tmp") $(Quote $o) >nul`""
    $p = Start-Process -FilePath $env:ComSpec -ArgumentList $line -NoNewWindow -PassThru
    $null = $p.Handle # keeps the exit code available
    $script:running += $p
}
while ($script:running.Count) { Wait-One }
if ($script:failed) { Write-Host "compilation failed"; exit 1 }

# A response file avoids the command line length limit.
$list = "$obj\link.rsp"
[IO.File]::WriteAllLines($list, [string[]]@($objects + $runtime | ForEach-Object { Quote ($_ -replace '\\', '/') }))
& $clang "@$list" -o $Output @LIBS@
if ($LASTEXITCODE -ne 0) { Write-Host "linking failed"; exit 1 }
Write-Host "built $Output"
