#!/bin/sh
# Recompiles this program. Needs only clang 19 or newer (set $CLANG if it is
# not on the PATH). Unchanged modules are not compiled again.
#
# usage: build.sh [-o OUTPUT] [-j JOBS] [CLANG_FLAGS...]
#
# The flags follow the default -O2 when compiling and linking, so -O3 replaces
# it and -g adds to it.
set -eu
root=$(cd "$(dirname "$0")" && pwd)
output=$root/@NAME@
jobs=$(( ($(getconf _NPROCESSORS_ONLN) + 1) / 2 ))
# One quoted flag per line, as in a clang response file.
flags='"-O2"'
while [ $# -gt 0 ]; do
    case $1 in
        -o) output=${2:?-o needs a value}; shift ;;
        -j) jobs=${2:?-j needs a value}; shift ;;
        *) flags="$flags
\"$(printf '%s\n' "$1" | sed 's/[\\"]/\\&/g')\"" ;;
    esac
    shift
done
clang=${CLANG:-clang}
runtime=$root/runtime/@RUNTIME@
[ -f "$runtime" ] || { echo "missing $runtime" >&2; exit 1; }

# Each set of flags has its own objects.
obj=$root/obj/$(printf '%s\n' "$flags" | cksum | tr ' ' '-')
mkdir -p "$obj"
printf '%s\n' "$flags" > "$obj/flags.rsp"

# Compile to a temporary name, so an interrupted build leaves no bad object.
"$clang" "@$obj/flags.rsp" -std=c23 -Wno-unused-command-line-argument -c "$root/data.c" -o "$obj/data.o"
export clang obj
printf '%s\0' "$root/main.ll" "$root"/code/*.ll | xargs -0 -n 1 -P "$jobs" sh -c '
    o=$obj/$(basename "$1" .ll).o
    [ "$o" -nt "$1" ] && exit 0
    "$clang" "@$obj/flags.rsp" -Wno-override-module -Wno-unused-command-line-argument -c "$1" -o "$o.tmp" && mv "$o.tmp" "$o" || exit 255
' sh

set -- "$obj/main.o" "$obj/data.o"
for m in "$root"/code/*.ll; do set -- "$@" "$obj/$(basename "$m" .ll).o"; done
"$clang" "@$obj/flags.rsp" -Wno-unused-command-line-argument "$@" "$runtime" -o "$output" @LIBS@
echo "built $output"
