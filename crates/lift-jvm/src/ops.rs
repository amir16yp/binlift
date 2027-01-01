//! The instructions: their lengths and names.

const NAMES: &str = "nop aconst_null iconst_m1 iconst_0 iconst_1 iconst_2 iconst_3 iconst_4 iconst_5 lconst_0 lconst_1 \
fconst_0 fconst_1 fconst_2 dconst_0 dconst_1 bipush sipush ldc ldc_w ldc2_w iload lload fload dload aload iload_0 \
iload_1 iload_2 iload_3 lload_0 lload_1 lload_2 lload_3 fload_0 fload_1 fload_2 fload_3 dload_0 dload_1 dload_2 \
dload_3 aload_0 aload_1 aload_2 aload_3 iaload laload faload daload aaload baload caload saload istore lstore fstore \
dstore astore istore_0 istore_1 istore_2 istore_3 lstore_0 lstore_1 lstore_2 lstore_3 fstore_0 fstore_1 fstore_2 \
fstore_3 dstore_0 dstore_1 dstore_2 dstore_3 astore_0 astore_1 astore_2 astore_3 iastore lastore fastore dastore \
aastore bastore castore sastore pop pop2 dup dup_x1 dup_x2 dup2 dup2_x1 dup2_x2 swap iadd ladd fadd dadd isub lsub \
fsub dsub imul lmul fmul dmul idiv ldiv fdiv ddiv irem lrem frem drem ineg lneg fneg dneg ishl lshl ishr lshr iushr \
lushr iand land ior lor ixor lxor iinc i2l i2f i2d l2i l2f l2d f2i f2l f2d d2i d2l d2f i2b i2c i2s lcmp fcmpl fcmpg \
dcmpl dcmpg ifeq ifne iflt ifge ifgt ifle if_icmpeq if_icmpne if_icmplt if_icmpge if_icmpgt if_icmple if_acmpeq \
if_acmpne goto jsr ret tableswitch lookupswitch ireturn lreturn freturn dreturn areturn return getstatic putstatic \
getfield putfield invokevirtual invokespecial invokestatic invokeinterface invokedynamic new newarray anewarray \
arraylength athrow checkcast instanceof monitorenter monitorexit wide multianewarray ifnull ifnonnull goto_w jsr_w";

pub fn name(op: u8) -> &'static str {
    NAMES.split_whitespace().nth(op as usize).unwrap_or("?")
}

pub fn be32(code: &[u8], at: usize) -> i32 {
    code.get(at..at + 4).map_or(0, |b| i32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

/// The length of the instruction at `pc`, if it is all there.
pub fn length(code: &[u8], pc: usize) -> Option<usize> {
    let pad = 3 - (pc & 3);
    let n = match *code.get(pc)? {
        0x10 | 0x12 | 0x15..=0x19 | 0x36..=0x3a | 0xa9 | 0xbc => 2,
        0x11 | 0x13 | 0x14 | 0x84 | 0x99..=0xa8 | 0xb2..=0xb8 | 0xbb | 0xbd | 0xc0 | 0xc1 | 0xc6 | 0xc7 => 3,
        0xc5 => 4,
        0xb9 | 0xba | 0xc8 | 0xc9 => 5,
        0xc4 => {
            if *code.get(pc + 1)? == 0x84 {
                6
            } else {
                4
            }
        }
        0xaa => {
            let at = pc + 1 + pad;
            let count = i64::from(be32(code, at + 8)) - i64::from(be32(code, at + 4)) + 1;
            1 + pad + 12 + 4 * usize::try_from(count).ok().filter(|&c| c <= code.len())?
        }
        0xab => {
            let at = pc + 1 + pad;
            let count = usize::try_from(be32(code, at + 4)).ok().filter(|&c| c <= code.len())?;
            1 + pad + 8 + 8 * count
        }
        0xca.. => return None,
        _ => 1,
    };
    (pc + n <= code.len()).then_some(n)
}
