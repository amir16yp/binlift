#!/bin/sh
# Recompiles this Windows program for the browser, into a folder for a web
# server. Needs clang 19 or newer that can compile for wasm32 (set $CLANG) and
# wasm-ld (set $WASM_LD), which Rust also ships. Unchanged modules are not
# compiled again.
#
# usage: build-web.sh [-o OUTPUT] [-j JOBS] [CLANG_FLAGS...]
set -eu
root=$(cd "$(dirname "$0")" && pwd)
output=$root/web
jobs=$(( ($(getconf _NPROCESSORS_ONLN) + 1) / 2 ))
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
if [ -z "${CLANG:-}" ]; then
    # Apple's clang has no WebAssembly.
    for CLANG in clang /opt/homebrew/opt/llvm/bin/clang /usr/local/opt/llvm/bin/clang; do
        "$CLANG" --target=wasm32-unknown-unknown -x c -c /dev/null -o /dev/null 2>/dev/null && break
    done
fi
clang=$CLANG
if [ -z "${WASM_LD:-}" ]; then
    WASM_LD=$(command -v wasm-ld || ls "$(rustc --print sysroot)"/lib/rustlib/*/bin/gcc-ld/wasm-ld | head -n 1)
fi
runtime=${RUNTIME:-$root/runtime/web-libwin_web.a}

obj=$root/obj-web/$(printf '%s\n' "$flags" | cksum | tr ' ' '-')
mkdir -p "$obj"
printf '%s\n' "\"--target=wasm32-unknown-unknown\"" "\"-mtail-call\"" "\"-matomics\"" "\"-mbulk-memory\"" "$flags" > "$obj/flags.rsp"

echo compiling
"$clang" "@$obj/flags.rsp" -std=c23 -Wno-unused-command-line-argument -c "$root/data.c" -o "$obj/data.o"
export clang obj
printf '%s\0' "$root/main.ll" "$root"/code/*.ll | xargs -0 -n 1 -P "$jobs" sh -c '
    o=${1##*/}
    o=$obj/${o%.*}.o
    [ "$o" -nt "$1" ] && exit 0
    "$clang" "@$obj/flags.rsp" -Wno-override-module -Wno-unused-command-line-argument -c "$1" -o "$o.tmp" && mv "$o.tmp" "$o" && echo "  compiled ${1##*/}" || exit 255
' sh

echo linking
set -- "$obj/main.o" "$obj/data.o"
for m in "$root"/code/*.ll; do
    m=${m##*/}
    set -- "$@" "$obj/${m%.*}.o"
done
mkdir -p "$output"
# The program's memory is below 512 MB; the runtime's data, stack and heap
# begin there (GUEST_END in win-web).
"$WASM_LD" "$@" "$runtime" -o "$output/game.wasm" --no-entry --export=main --export=bl_thread_main \
    --export=__stack_pointer --import-memory --shared-memory --no-check-features --initial-memory=603979776 \
    --max-memory=1073741824 --no-stack-first --global-base=536870912 -z stack-size=8388608 --fatal-warnings
gzip -9 -n -f "$output/game.wasm"
cp "$root"/page/* "$output"/
rm -rf "$output/files"
cp -R "$root/files" "$output/files"
cp "$root/files.json" "$root/left.json" "$output/"
[ ! -f "$root/favicon.ico" ] || cp "$root/favicon.ico" "$output/"
echo "built $output"
