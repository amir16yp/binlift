#!/bin/sh
# Recompiles this program. Needs only clang 19 or newer (set $CLANG if it is
# not on the PATH). Unchanged modules are not compiled again.
# usage: build.sh [OUTPUT] [OPT_LEVEL]
set -eu
root=$(cd "$(dirname "$0")" && pwd)
output=${1:-$root/@NAME@}
opt=${2:-2}
clang=${CLANG:-clang}
runtime=$root/runtime/@RUNTIME@
[ -f "$runtime" ] || { echo "missing $runtime" >&2; exit 1; }

obj=$root/obj/O$opt
mkdir -p "$obj"
jobs=$(( ($(getconf _NPROCESSORS_ONLN) + 1) / 2 ))

# Compile to a temporary name, so an interrupted build leaves no bad object.
"$clang" "-O$opt" -std=c23 -c "$root/data.c" -o "$obj/data.o"
export clang opt obj
printf '%s\0' "$root/main.ll" "$root"/code/*.ll | xargs -0 -n 1 -P "$jobs" sh -c '
    o=$obj/$(basename "$1" .ll).o
    [ "$o" -nt "$1" ] && exit 0
    "$clang" "-O$opt" -Wno-override-module -c "$1" -o "$o.tmp" && mv "$o.tmp" "$o" || exit 255
' sh

set -- "$obj/main.o" "$obj/data.o"
for m in "$root"/code/*.ll; do set -- "$@" "$obj/$(basename "$m" .ll).o"; done
"$clang" "$@" "$runtime" -o "$output" @LIBS@
echo "built $output"
