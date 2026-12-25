//! The loader at the beginning of a cartridge.
//!
//! It is encrypted with RSA so that only Atari could make cartridges. The
//! console decrypts it with the public key: exponent 3 and the modulus below.
//! A count of blocks, subtracted from 256, comes first. Each block is a
//! number of 51 bytes; decrypted, 50 of them are differences between successive
//! bytes of the loader.

const SIZE: usize = 51;
type Number = [u8; SIZE];

/// Most significant byte first.
#[rustfmt::skip]
const MODULUS: Number = [
    0x35, 0xb5, 0xa3, 0x94, 0x28, 0x06, 0xd8, 0xa2, 0x26, 0x95, 0xd7, 0x71, 0xb2, 0x3c, 0xfd, 0x56, 0x1c,
    0x4a, 0x19, 0xb6, 0xa3, 0xb0, 0x26, 0x00, 0x36, 0x5a, 0x30, 0x6e, 0x3c, 0x4d, 0x63, 0x38, 0x1b, 0xd4,
    0x1c, 0x13, 0x64, 0x89, 0x36, 0x4c, 0xf2, 0xba, 0x2a, 0x58, 0xf4, 0xfe, 0xe1, 0xfd, 0xac, 0x7e, 0x79,
];

/// `a + b`, reduced. Both must be reduced already; the sum then fits.
fn add(a: &Number, b: &Number) -> Number {
    let mut sum = [0; SIZE];
    let mut carry = 0;
    for n in (0..SIZE).rev() {
        let v = a[n] as u16 + b[n] as u16 + carry;
        sum[n] = v as u8;
        carry = v >> 8;
    }
    reduce(sum)
}

fn reduce(mut v: Number) -> Number {
    while v >= MODULUS {
        let mut borrow = 0;
        for n in (0..SIZE).rev() {
            let d = v[n] as i16 - MODULUS[n] as i16 - borrow;
            v[n] = d as u8;
            borrow = (d < 0) as i16;
        }
    }
    v
}

fn multiply(a: &Number, b: &Number) -> Number {
    let mut product = [0; SIZE];
    for bit in (0..SIZE * 8).rev() {
        product = add(&product, &product);
        if a[SIZE - 1 - bit / 8] >> (bit % 8) & 1 != 0 {
            product = add(&product, b);
        }
    }
    product
}

/// The loader, and the bytes it took up. `None` if there is none.
pub fn loader(rom: &[u8]) -> Option<(Vec<u8>, usize)> {
    // More would not fit into the page it is loaded to.
    let count = 256 - *rom.first()? as usize;
    let encrypted = rom.get(1..1 + count * SIZE).filter(|_| count <= 5)?;
    let mut out = Vec::new();
    let mut sum = 0u8;
    for block in encrypted.chunks(SIZE) {
        let mut v: Number = block.try_into().unwrap();
        v.reverse();
        let v = reduce(v);
        let plain = multiply(&multiply(&v, &v), &v);
        // The first byte is the same in every valid block.
        if plain[0] != PADDING {
            return None;
        }
        for b in plain[1..].iter().rev() {
            sum = sum.wrapping_add(*b);
            out.push(sum);
        }
    }
    Some((out, 1 + count * SIZE))
}

const PADDING: u8 = 0x15;

/// The one that programs made with cc65 have, by Karri Kaksonen.
#[cfg(test)]
#[rustfmt::skip]
pub const LOADER: [u8; 52] = [
    0xff, 0x81, 0xca, 0x33, 0xbe, 0x80, 0xa2, 0xc4, 0x6d, 0x98, 0xfe, 0x8d, 0xbc, 0x66, 0xc0, 0x7a,
    0x09, 0x50, 0x23, 0x28, 0x18, 0xc8, 0x06, 0x70, 0x58, 0x4f, 0x1b, 0xe1, 0xc7, 0x90, 0x08, 0xcd,
    0x1a, 0x6e, 0x5a, 0x45, 0x32, 0xd7, 0x6d, 0xc6, 0x8a, 0xe5, 0xd8, 0x5c, 0xa0, 0xe8, 0x4f, 0x7a,
    0x5f, 0x73, 0x8d, 0x22,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decrypts_a_known_loader() {
        let (plain, used) = loader(&LOADER).unwrap();
        assert_eq!(used, 52);
        #[rustfmt::skip]
        let want = [
            0x9c, 0xf9, 0xff,       // stz MAPCTL
            0xa9, 0x04,             // lda #4
            0x8d, 0x8c, 0xfd,       // sta SERCTL
            0xa9, 0x08,             // lda #8
            0x8d, 0x8b, 0xfd,       // sta IODAT
            0xa2, 0x00,             // ldx #0
            0xa0, 0x97,             // ldy #$97
            0xad, 0xb2, 0xfc,       // lda RCART0
            0x9d, 0x68, 0xfb,       // sta EXE,x
            0xe8,                   // inx
            0x88,                   // dey
            0xd0, 0xf6,             // bne rloop1
            0x4c, 0x68, 0xfb,       // jmp EXE
        ];
        assert_eq!(plain[..want.len()], want, "{plain:02x?}");
    }

    #[test]
    fn rejects_what_was_not_signed() {
        let mut bad = LOADER;
        bad[20] ^= 1;
        assert!(loader(&bad).is_none());
        assert!(loader(&[]).is_none() && loader(&LOADER[..30]).is_none());
    }
}
