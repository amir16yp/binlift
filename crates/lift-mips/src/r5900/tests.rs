use super::*;

/// Fields of an instruction with opcode `op`.
fn word(op: u32, rs: u32, rt: u32, rd: u32, sa: u32, funct: u32) -> u32 {
    op << 26 | rs << 21 | rt << 16 | rd << 11 | sa << 6 | funct
}

#[test]
fn decodes_what_is_its_own() {
    assert_eq!(decode(word(30, 29, 4, 0, 0, 0)).op, Op::Lq);
    assert_eq!(decode(word(28, 4, 5, 2, 0, 24)).op, Op::Mult1);
    assert_eq!(decode(word(28, 4, 5, 2, 18, 9)).op, Op::Mmi);
    // The R5900 lacks `dmult`.
    assert_eq!(decode(word(0, 4, 5, 0, 0, 28)).op, Op::Undefined);
}

#[test]
fn parallel_instructions() {
    let mut s = State::default();
    (s.r[4], s.up[4]) = (0x0004_0003_0002_0001, 0x0008_0007_0006_0005);
    (s.r[5], s.up[5]) = (0x7fff_0030_0020_0010, 0x0080_0070_0060_0050);
    // paddh, paddsh, pextlw and pcpyud to $6.
    assert!(s.mmi(word(28, 4, 5, 6, 4, 8)));
    assert_eq!(s.r[6], 0x8003_0033_0022_0011);
    assert!(s.mmi(word(28, 4, 5, 6, 20, 8)));
    assert_eq!(s.r[6], 0x7fff_0033_0022_0011);
    assert!(s.mmi(word(28, 4, 5, 6, 18, 8)));
    assert_eq!((s.r[6], s.up[6]), (0x0002_0001_0020_0010, 0x0004_0003_7fff_0030));
    assert!(s.mmi(word(28, 4, 5, 6, 14, 41)));
    assert_eq!((s.r[6], s.up[6]), (s.up[4], s.up[5]));
}

#[test]
fn floating_point_saturates() {
    let mut s = State::default();
    s.f[1] = 1.0f32.to_bits();
    // div.s $f2, $f1, $f0
    s.fpu(word(17, 16, 0, 1, 2, 3));
    assert_eq!(s.f[2], 0x7f7f_ffff);
    s.f[3] = 0x7f7f_ffff;
    s.fpu(word(17, 16, 3, 3, 2, 0));
    assert_eq!(s.f[2], 0x7f7f_ffff);
}

#[test]
fn vector_unit() {
    let mut s = State::default();
    s.vf[1] = [1.0f32, 2.0, 3.0, 4.0].map(f32::to_bits);
    // vmul.xyzw $vf2, $vf1, $vf1 and vaddw.x $vf3, $vf2, $vf0
    assert!(s.vu(word(18, 16 + 15, 1, 1, 2, 42)));
    assert_eq!(s.vf[2].map(f32::from_bits), [1.0, 4.0, 9.0, 16.0]);
    assert!(s.vu(word(18, 16 + 8, 0, 2, 3, 3)));
    assert_eq!(s.vf[3].map(f32::from_bits), [2.0, 0.0, 0.0, 0.0]);
}
