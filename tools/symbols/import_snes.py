"""Turn published SNES disassemblies into symbol databases for binlift.

    python -I tools/symbols/import_snes.py SOURCES metadbs/symbols/snes

SOURCES holds clones of the repositories below, each in a directory named
owner__repository. Only names, addresses, sizes and short notes are taken; a
source that is not there is skipped.
"""

import json
import pathlib
import re
import subprocess
import sys

MODE_X, MODE_M = 1, 2


def read(path):
    return path.read_text(encoding="utf-8", errors="replace").splitlines()


def source(repo, directory, license):
    revision = subprocess.run(
        ["git", "-C", str(directory), "rev-parse", "HEAD"], capture_output=True, text=True
    ).stdout.strip()
    return {"id": repo, "url": f"https://github.com/{repo}", "license": license, "revision": revision}


def symbol(addr, kind, name, **more):
    out = {"addr": f"0x{addr:06x}", "kind": kind, "name": name}
    out.update({k: v for k, v in more.items() if v is not None})
    return out


def size_by_neighbour(symbols, limit=0x100):
    """A variable without a size reaches to the next one, within reason."""
    data = sorted(((int(s["addr"], 16), s) for s in symbols if s["kind"] == "data"), key=lambda pair: pair[0])
    for (at, s), (after, _) in zip(data, data[1:]):
        if "size" not in s and 1 < after - at <= limit:
            s["size"] = after - at


def variables_h(path):
    """`#define name (*(uint8*)(g_ram+0x10))` and the like."""
    sizes = {"uint8": 1, "int8": 1, "uint16": 2, "int16": 2, "uint32": 4, "int32": 4}
    define = re.compile(r"#define\s+(\w+)\s+\((\*?)\((\w+)\s*\*\)\s*\(g_ram\s*\+\s*(0x[0-9a-fA-F]+|\d+)\)\)")
    out = {}
    for line in read(path):
        m = define.match(line)
        if m:
            name, scalar, ty, offset = m.groups()
            addr = 0x7E0000 + int(offset, 0)
            if not placeholder(name):
                out.setdefault(addr, symbol(addr, "data", name, size=sizes.get(ty) if scalar else None))
    return out


def placeholder(name):
    """Names that a tool made up say nothing."""
    return bool(
        re.fullmatch(r"(?i)[A-Z]\d*_*|(byte|word|dword|unk|off|CODE|ADDR|DATA|Return|sub|loc)_?[0-9A-F]{4,6}(_\w)?", name)
    )


def smw(directory):
    labels = re.compile(r"^\s*([A-Za-z_]\w*):")
    ram = {m[1] for f in ("rammap.asm", "hardware_registers.asm") for l in read(directory / f) if (m := labels.match(l))}
    out = []
    for line in read(directory / "SMW_U.sym"):
        m = re.fullmatch(r"([0-9A-F]{8}) (\S+)", line.strip())
        if not m:
            continue
        addr, name = int(m[1], 16), m[2]
        bank, low = addr >> 16, addr & 0xFFFF
        if name.startswith(":") or placeholder(name):
            continue
        if bank in (0x70, 0x7E, 0x7F) or low < 0x8000:
            # Low addresses are also those of the sound processor's program.
            if name in ram:
                out.append(symbol(addr, "data", name))
        else:
            out.append(symbol(addr, "code", name))
    size_by_neighbour(out)
    return out


def snesrev(directory, names):
    """Names of ROM locations from a list, variables from the C port."""
    variables = variables_h(directory / "src" / "variables.h")
    out = []
    for line in read(directory / names):
        m = re.match(r"0x([0-9a-fA-F]+):?\s+(\w+)", line)
        if not m:
            continue
        addr, name = int(m[1], 16), m[2]
        if placeholder(name):
            continue
        if addr >> 16 in (0x7E, 0x7F):
            variables.setdefault(addr, symbol(addr, "data", name))
        elif addr >> 16 == 0 and addr < 0x8000 or addr >> 16 == 0x70 or re.match(r"k[A-Z]", name):
            out.append(symbol(addr, "data", name))
        elif addr & 0xFFFF >= 0x8000:
            out.append(symbol(addr, "code", name))
    out += variables.values()
    size_by_neighbour(out)
    return out


def mana(directory):
    def lines(file):
        for path in sorted((directory / "db" / "modules").glob(f"*/{file}")):
            yield from read(path)

    def address(bank, low):
        return int(bank, 16) << 16 | int(low, 16)

    # A routine can be lifted even if nothing is seen to lead to it, because the
    # source says how wide the registers are there.
    modes = {}
    for line in lines("code.txt"):
        if m := re.match(r"code (\w\w):(\w{4})-\S+ m(8|16) x(8|16)", line):
            modes[address(m[1], m[2])] = (MODE_M if m[3] == "8" else 0) | (MODE_X if m[4] == "8" else 0)
    notes = {}
    for line in lines("comments.txt"):
        if m := re.match(r"(\w\w):(\w{4}) head (.*)", line):
            notes.setdefault(address(m[1], m[2]), []).append(m[3].strip())

    out = []
    for line in lines("labels.txt"):
        if m := re.match(r"(\w\w):(\w{4}) (\w+) (\S+)", line):
            addr, kind, name = address(m[1], m[2]), m[3], m[4]
            if placeholder(name):
                continue
            note = " ".join(notes.get(addr, [])) or None
            if note and len(note) > 200:
                note = note[:200].rsplit(" ", 1)[0] + " ..."
            if kind == "routine":
                out.append(symbol(addr, "function", name, mode=modes.get(addr), note=note))
            else:
                out.append(symbol(addr, "code" if kind in ("label", "local") else "data", name, note=note))
    seen = set()
    for line in lines("ram.txt"):
        if m := re.match(r"(7[EF]):(\w{4}) (\$[0-9A-Fa-f]+|\d+) (\w+)(.*)", line):
            addr = address(m[1], m[2])
            # Variables of one routine share their addresses with others.
            if re.search(r"\b(in|scope)=", m[5].split("note=")[0]) or addr in seen:
                continue
            seen.add(addr)
            size = int(m[3][1:], 16) if m[3].startswith("$") else int(m[3])
            out.append(symbol(addr, "data", m[4], size=size))
    return out


def ff6(directory):
    """The annotated listing: a label and its description precede its address."""
    out, label, note = [], None, None
    for line in read(directory / "notes" / "ff3u.asm"):
        if m := re.match(r"; \[ (.+?) \]", line):
            note = m[1]
        elif m := re.match(r"([A-Za-z_]\w*):", line):
            label = m[1]
        elif m := re.match(r"([C-F][0-9A-F])/([0-9A-F]{4}):", line):
            if label and not placeholder(label) and not re.fullmatch(r"_?[0-9a-fA-F]{4,6}", label):
                addr = int(m[1], 16) << 16 | int(m[2], 16)
                out.append(symbol(addr, "function" if note else "code", label, note=note))
            label = note = None
    return out


GAMES = [
    # sha1, title, repository, license, importer
    ("6b47bb75d16514b6a476aa0c73a683a2a4c18765", "Super Mario World (USA)",
     "IsoFrieze/SMWDisX", "none stated", smw),
    ("da957f0d63d14cb441d215462904c4fa8519c613", "Super Metroid (Japan, USA)",
     "snesrev/sm", "MIT", lambda d: snesrev(d, pathlib.Path("assets") / "names.txt")),
    ("6d4f10a8b10e10dbe624cb23cf03b88bb8252973", "The Legend of Zelda: A Link to the Past (USA)",
     "snesrev/zelda3", "MIT", lambda d: snesrev(d, pathlib.Path("other") / "names.txt")),
    ("8133041a363e3cc68cedef40b49b6d20d03c505d", "Secret of Mana (USA)",
     "verdite-project/secret-of-mana-disasm", "MIT", mana),
    ("4f37e4274ac3b2ea1bedb08aa149d8fc5bb676e7", "Final Fantasy III (USA) v1.0",
     "everything8215/ff6", "GPL-3.0", ff6),
]


def main():
    sources, output = map(pathlib.Path, sys.argv[1:3])
    output.mkdir(parents=True, exist_ok=True)
    for sha1, title, repo, license, importer in GAMES:
        directory = sources / repo.replace("/", "__")
        if not directory.is_dir():
            print(f"{title}: no {directory.name}, skipped")
            continue
        symbols = sorted(importer(directory), key=lambda s: (s["addr"], s["kind"], s["name"]))
        head = json.dumps(
            {"sha1": sha1, "platform": "snes", "title": title, "sources": [source(repo, directory, license)]},
            indent=2,
        )
        rows = ",\n".join("    " + json.dumps(s) for s in symbols)
        # One symbol to a line, so that differences read well.
        text = f'{head[:-2]},\n  "symbols": [\n{rows}\n  ]\n}}\n'
        (output / f"{sha1}.json").write_text(text, encoding="utf-8", newline="\n")
        kinds = {k: sum(s["kind"] == k for s in symbols) for k in ("function", "code", "data")}
        print(f"{title}: {kinds}, {sum('mode' in s for s in symbols)} with a decoder mode")


if __name__ == "__main__":
    main()
