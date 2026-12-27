#!/bin/sh
# Recompiles this program. Needs only clang 19 or newer (set $CLANG if it is
# not on the PATH). Unchanged modules are not compiled again.
#
# usage: build.sh [-o OUTPUT] [-j JOBS] [CLANG_FLAGS...]
#
# For macOS and Linux; build.cmd is for Windows. The runtime library of this
# system is taken from runtime/, or from $RUNTIME.
#
# The flags follow the default -O2 when compiling and linking, so -O3 replaces
# it and -g adds to it.
set -eu
root=$(cd "$(dirname "$0")" && pwd)
output=$root/@OUTPUT@
jobs=$(( ($(getconf _NPROCESSORS_ONLN) + 1) / 2 ))
# One quoted flag per line, as in a clang response file.
flags='"-O2"'
fixed='@FIXED@'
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

case $(uname -s) in
    Darwin) system=macos triple=apple-darwin libs="@MACOS_LIBS@" ;;
    *) system=linux triple=unknown-linux-gnu libs="@LINUX_LIBS@" ;;
esac
machine=$(uname -m)
[ "$machine" != arm64 ] || machine=aarch64
runtime=${RUNTIME:-$root/runtime/$system-$machine/@RUNTIME@}
if [ ! -f "$runtime" ]; then
    echo "missing $runtime" >&2
    echo "In the source of binlift, run: cargo build --release -p @PACKAGE@ --target $machine-$triple" >&2
    echo "Then copy target/$machine-$triple/release/@RUNTIME@ there, or name it in \$RUNTIME." >&2
    exit 1
fi

# Each set of flags has its own objects.
obj=$root/obj/$(printf '%s\n' "$flags" | cksum | tr ' ' '-')
mkdir -p "$obj"
[ -z "$fixed" ] || flags="$fixed
$flags"
printf '%s\n' "$flags" > "$obj/flags.rsp"

# Compile to a temporary name, so an interrupted build leaves no bad object.
echo compiling
"$clang" "@$obj/flags.rsp" -std=c23 -Wno-unused-command-line-argument -c "$root/data.c" -o "$obj/data.o"
export clang obj
printf '%s\0' "$root/main.ll" "$root"/code/*.[lm]* | xargs -0 -n 1 -P "$jobs" sh -c '
    o=${1##*/}
    o=$obj/${o%.*}.o
    [ "$o" -nt "$1" ] && exit 0
    "$clang" "@$obj/flags.rsp" -Wno-override-module -Wno-unused-command-line-argument -c "$1" -o "$o.tmp" && mv "$o.tmp" "$o" && echo "  compiled ${1##*/}" || exit 255
' sh

echo linking
set -- "$obj/main.o" "$obj/data.o"
for m in "$root"/code/*.[lm]*; do
    m=${m##*/}
    set -- "$@" "$obj/${m%.*}.o"
done
@LINK@
echo "built $output"
