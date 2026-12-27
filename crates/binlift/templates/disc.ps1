# Rebuilds this disc image from the sources. Needs nasm (set $env:NASM if it is
# not on the PATH).
#
# usage: build.cmd [-o OUTPUT]
#
# src\...\main.asm are assembled, files\... are copied, and both are written
# into a copy of original.iso. A file may grow only as far as the space it
# already occupies (to the end of its last sector or cluster).
$ErrorActionPreference = "Stop"
$root = $PSScriptRoot
$output = "$root\@NAME@.iso"
for ($i = 0; $i -lt $args.Count; $i++) {
    if ($args[$i] -ceq "-o" -and $i + 1 -lt $args.Count) { $output = $args[++$i] }
    else { throw "usage: build.cmd [-o OUTPUT]" }
}
$output = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($output)
$nasm = if ($env:NASM) { $env:NASM } else { "nasm" }

$image = [IO.File]::ReadAllBytes("$root\original.iso")
# The boot sector is written last: nothing else may overwrite it.
$items = Get-Content -Raw -LiteralPath "$root\disc.json" | ConvertFrom-Json
New-Item -ItemType Directory -Force "$root\obj" | Out-Null
$assembled = 0
$changed = 0
$number = 0
foreach ($item in $items) {
    $number++
    $source = "$root\$($item.source)"
    if ($item.assemble) {
        Write-Host "  [$number/$(@($items).Count)] assembling $($item.source)"
        & $nasm -f bin -w-all -o "$root\obj\current.bin" $source
        if ($LASTEXITCODE -ne 0) { Write-Host "cannot assemble $($item.source)"; exit 1 }
        $bytes = [IO.File]::ReadAllBytes("$root\obj\current.bin")
        $assembled++
    } else {
        $bytes = [IO.File]::ReadAllBytes($source)
    }
    $room = 0
    foreach ($e in $item.extents) { $room += $e[1] }
    if ($bytes.Length -gt $room) {
        Write-Host "$($item.source) is $($bytes.Length) bytes, but there is room for $room"
        exit 1
    }
    # Untouched files keep even the unused bytes after their end.
    $same = $bytes.Length -eq $item.size
    $done = 0
    foreach ($e in $item.extents) {
        $n = [Math]::Min($e[1], $item.size - $done)
        for ($k = 0; $same -and $k -lt $n; $k++) { if ($image[$e[0] + $k] -ne $bytes[$done + $k]) { $same = $false } }
        $done += $n
    }
    if ($same) { continue }
    $changed++
    $done = 0
    foreach ($e in $item.extents) {
        [Array]::Clear($image, $e[0], $e[1])
        $n = [Math]::Max(0, [Math]::Min($e[1], $bytes.Length - $done))
        [Array]::Copy($bytes, $done, $image, $e[0], $n)
        $done += $n
    }
    if ($bytes.Length -ne $item.size -and $null -ne $item.size_field) {
        $size = [BitConverter]::GetBytes([uint32]$bytes.Length)
        [Array]::Copy($size, 0, $image, $item.size_field, 4)
        if ($item.big_endian_too) {
            [Array]::Reverse($size)
            [Array]::Copy($size, 0, $image, $item.size_field + 4, 4)
        }
    }
}
[IO.File]::WriteAllBytes($output, $image)
Write-Host "assembled $assembled sources; $changed files differ from the original"
Write-Host "built $output"
