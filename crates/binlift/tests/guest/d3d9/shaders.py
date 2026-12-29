"""Makes shaders.h with Microsoft's compiler, which every Windows has. Run it on
Windows after changing a shader: python shaders.py"""
import ctypes
import os

HLSL = {
    "vs_plain": ("vs_2_0", """
        float4x4 m : register(c0); float4 tint : register(c4);
        void main(float4 p : POSITION, float2 t : TEXCOORD0, out float4 op : POSITION, out float4 oc : COLOR0, out float2 ot : TEXCOORD0) {
            op = mul(p, m); oc = tint; ot = t; }"""),
    "vs_plain3": ("vs_3_0", """
        void main(float4 p : POSITION, float2 t : TEXCOORD0, out float4 op : POSITION, out float2 ot : TEXCOORD0, out float4 on : NORMAL2) {
            op = float4(p.xy, 0.5, 1); ot = t; on = float4(t.yx, p.xy); }"""),
    "ps_modulate": ("ps_2_0", """
        sampler s : register(s0);
        float4 main(float4 c : COLOR0, float2 t : TEXCOORD0) : COLOR { return tex2D(s, t) * c; }"""),
    "ps_kill": ("ps_2_0", """
        sampler s : register(s0);
        float4 main(float2 t : TEXCOORD0) : COLOR {
            clip(0.9 - length(t * 2 - 1));
            float4 a = tex2Dproj(s, float4(t * 2, 0, 2)), b = tex2Dbias(s, float4(t, 0, 2));
            return t.x + t.y < 1 ? a : b; }"""),
    "vs_loop": ("vs_3_0", """
        float4 table[8] : register(c10); int n : register(i0); bool flip : register(b0); float4 index : register(c0);
        void main(float4 p : POSITION, float2 t : TEXCOORD0, out float4 op : POSITION, out float4 oc : COLOR0) {
            float4 sum = 0;
            for (int i = 0; i < n; i++) sum += table[i] * (i + 1);
            if (flip) sum = sum.zyxw;
            op = float4(p.xy, 0.5, 1);
            oc = lerp(sum * 0.1, table[(int)(index.x + t.x * 3.0)], t.y); oc.w = 1; }"""),
    "ps_color3": ("ps_3_0", "float4 main(float4 c : COLOR0) : COLOR { return c; }"),
    "ps_place": ("ps_3_0", """
        sampler s : register(s0); float4 origin : register(c0);
        float4 main(float2 t : TEXCOORD0, float4 n : NORMAL2, float2 v : VPOS, float face : VFACE) : COLOR {
            float2 at = v - origin.xy;
            float4 c = float4(at / 64, 0, 1);
            [branch] if (fmod(at.x, 8) < 1) c = tex2Dlod(s, float4(t, 0, 0));
            else [loop] for (int i = 0; i < 4; i++) { if (at.y < i * 16) break; c.b += 0.2; }
            c.rg *= 0.5 + 0.5 * n.xy;
            return face > 0 ? c : 1 - c; }"""),
    "ps_derivative": ("ps_3_0", """
        sampler s : register(s0);
        float4 main(float2 t : TEXCOORD0) : COLOR {
            float4 slope = float4(ddx(t.x) * 32, ddy(t.y) * 32, 0, 1);
            return t.x < 0.5 ? slope : tex2Dgrad(s, t, ddx(t) * 4, ddy(t) * 4); }"""),
    "ps_two": ("ps_2_0", """
        void main(float2 t : TEXCOORD0, out float4 a : COLOR0, out float4 b : COLOR1) { a = float4(t, 0, 1); b = float4(0, t, 1); }"""),
    "ps_wide": ("ps_2_0", """
        float4 main(float2 t : TEXCOORD0) : COLOR { return float4(t.x * 4 - 1, t.y * 3, 0.1, 1); }"""),
    "ps_unwide": ("ps_2_0", """
        sampler s : register(s0);
        float4 main(float2 t : TEXCOORD0) : COLOR { return (tex2D(s, t) + 1) / 5; }"""),
    "ps_cube": ("ps_2_0", """
        samplerCUBE s : register(s0);
        float4 main(float2 t : TEXCOORD0) : COLOR { return texCUBE(s, float3(t * 4 - 2, 1)); }"""),
    "ps_volume": ("ps_2_0", """
        sampler3D s : register(s0);
        float4 main(float2 t : TEXCOORD0) : COLOR { return tex3D(s, float3(t, t.x)); }"""),
    "ps_depth": ("ps_2_0", """
        void main(float2 t : TEXCOORD0, float4 c : COLOR0, out float4 a : COLOR0, out float d : DEPTH) { a = c; d = t.x; }"""),
    "vs_fetch": ("vs_3_0", """
        sampler s : register(s0);
        void main(float4 p : POSITION, float2 t : TEXCOORD0, out float4 op : POSITION, out float4 oc : COLOR0) {
            float h = tex2Dlod(s, float4(t, 0, 0)).r;
            op = float4(p.x, p.y * h, 0.5, 1); oc = float4(h, t, 1); }"""),
    "vs_instance": ("vs_2_0", """
        void main(float4 p : POSITION, float2 t : TEXCOORD0, float4 place : TEXCOORD1, float4 c : COLOR0, out float4 op : POSITION, out float4 oc : COLOR0) {
            op = float4(p.xy * place.zw + place.xy, 0.5, 1); oc = c * (0.5 + 0.5 * t.x); }"""),
    "vs_types": ("vs_2_0", """
        void main(float4 p : POSITION, float2 t : TEXCOORD0, float3 n : NORMAL, float2 h : TEXCOORD1, float4 b : BLENDINDICES,
                  out float4 op : POSITION, out float4 oc : COLOR0) {
            op = float4(p.xy, 0.5, 1); oc = float4(n.x * 0.5 + 0.5, h.y, b.z / 255 + t.x * 0.2, 1); }"""),
    "vs_fog": ("vs_2_0", """
        void main(float4 p : POSITION, float2 t : TEXCOORD0, out float4 op : POSITION, out float4 oc : COLOR0, out float f : FOG) {
            op = float4(p.xy, 0.5, 1); oc = float4(1, 0.5, 0, 1); f = t.x; }"""),
}

ASM = {
    "vs_one": """vs_1_1
        def c5, 0.5, 1, 0, 2
        dcl_position v0
        dcl_texcoord0 v1
        m4x4 oPos, v0, c0
        mov oT0.xy, v1
        mul r0, v1.xyxy, c5.w
        frc r1.xy, r0
        mov a0.x, r0.x
        mov oD0, c[a0.x + 6]
        mov oD1, c5.z
        mov oT1.xyz, v1
        mov oT2.xyz, v1.yzxw
        mov oT3.xyz, v1.xxyw""",
    "ps_one": """ps_1_1
        def c0, 0.5, 0.25, 1, 0.75
        tex t0
        dp3_sat r0.rgb, t0_bx2, c0
        +mov r0.a, t0.b
        mad_x2 r0.rgb, r0, v0, 1-t0.a
        +mul_d2 r0.a, r0.b, v0.b
        lrp r0, v0, r0, t0""",
    "ps_bump": """ps_1_1
        tex t0
        texbem t1, t0
        mov r0, t1""",
    "ps_matrix": """ps_1_1
        tex t0
        texm3x3pad t1, t0_bx2
        texm3x3pad t2, t0_bx2
        texm3x3tex t3, t0_bx2
        mov r0, t3""",
    "ps_four": """ps_1_4
        def c0, 0.25, 0.5, 0.125, 1
        texld r0, t0
        texcrd r1.rgb, t0
        mad r1.rg, r0, c0.r, r1
        phase
        texld r2, r1
        cnd r0.rgb, r0, r2, 1-r2
        +mov r0.a, c0.a""",
    "ps_flow": """ps_3_0
        def c0, 0.5, 1, 0, 0.125
        defi i0, 4, 0, 2, 0
        defi i1, 3, 0, 0, 0
        defb b1, true
        dcl_texcoord0 v0.xy
        mov r0, c0.zzzy
        setp_gt p0, v0.xyxy, c0.x
        (p0.x) mov r0.r, c0.y
        (!p0.y) mov r0.g, c0.x
        loop aL, i0
          add r0.b, r0.b, c0.w
          break_gt r0.b, v0.x
        endloop
        rep i1
          callnz l0, b1
        endrep
        call l1
        mov oC0, r0
        ret
        label l0
        add r0.g, r0.g, c0.w
        ret
        label l1
        mad r0.r, r0.r, c0.x, v0_abs.y
        ret""",
}

lib = ctypes.WinDLL("d3dcompiler_47.dll")


def blob(p):
    table = ctypes.cast(ctypes.cast(p, ctypes.POINTER(ctypes.c_void_p))[0], ctypes.POINTER(ctypes.c_void_p))
    data = ctypes.WINFUNCTYPE(ctypes.c_void_p, ctypes.c_void_p)(table[3])(p)
    return ctypes.string_at(data, ctypes.WINFUNCTYPE(ctypes.c_size_t, ctypes.c_void_p)(table[4])(p))


def make(name, call):
    code, errors = ctypes.c_void_p(), ctypes.c_void_p()
    result = call(ctypes.byref(code), ctypes.byref(errors))
    if result:
        raise SystemExit(f"{name}: {result & 0xffffffff:x} {blob(errors).decode() if errors else ''}")
    data, words, i = blob(code), [], 1
    all_words = [int.from_bytes(data[i:i + 4], "little") for i in range(0, len(data), 4)]
    words.append(all_words[0])
    while i < len(all_words):  # without comments
        if all_words[i] & 0xffff == 0xfffe:
            i += 1 + (all_words[i] >> 16)
            continue
        n = all_words[i] >> 24 & 15 if all_words[0] >> 8 & 255 >= 2 else 0
        words += all_words[i:i + 1 + n]
        i += 1 + n
    lines = [", ".join(f"0x{w:08x}" for w in words[i:i + 10]) for i in range(0, len(words), 10)]
    return f"static const unsigned {name}[] = {{\n    " + ",\n    ".join(lines) + "};\n"


size, zero = ctypes.c_size_t, None
out = ["// Made by shaders.py.\n"]
for name, (target, text) in HLSL.items():
    text = text.encode()
    out.append(make(name, lambda c, e: lib.D3DCompile(text, size(len(text)), None, None, None, b"main", target.encode(), 0, 0, c, e)))
for name, text in ASM.items():
    text = "\n".join(line.strip() for line in text.splitlines()).encode()
    out.append(make(name, lambda c, e: lib.D3DAssemble(text, size(len(text)), None, None, None, 0, c, e)))
with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "shaders.h"), "w", newline="\n") as f:
    f.write("".join(out))
