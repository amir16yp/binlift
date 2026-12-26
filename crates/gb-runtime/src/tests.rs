use crate::bus::Bus;
use crate::cart::Cart;

fn bus(colour: bool) -> Bus {
    let mut rom = vec![0; 0x8000];
    rom[0x104..0x10c].copy_from_slice(&lift_gb::LOGO);
    Bus::new(Cart::new(&[(0, &rom)], None).unwrap(), colour)
}

#[test]
fn timer() {
    let mut b = bus(false);
    b.write(0xff04, 0, 0);
    b.write(0xff06, 0xfe, 0);
    b.write(0xff05, 0xfe, 0);
    b.write(0xff0f, 0, 0);
    // Counts every 16 ticks.
    b.write(0xff07, 5, 0);
    assert_eq!(b.next_event().min(1000), 32);
    assert_eq!(b.read(0xff05, 31), 0xff);
    assert_eq!(b.read(0xff0f, 31) & 4, 0);
    assert_eq!((b.read(0xff05, 32), b.read(0xff0f, 32) & 4), (0xfe, 4));
    assert_eq!(b.read(0xff04, 512), 2);
}

#[test]
fn colour_memory_and_dma() {
    let mut b = bus(true);
    for (bank, v) in [(2, 0x22), (3, 0x33)] {
        b.write(0xff70, bank, 0);
        b.write(0xd000, v, 0);
    }
    assert_eq!((b.read(0xd000, 0), b.read(0xf000, 0)), (0x33, 0x33));
    b.write(0xff70, 2, 0);
    assert_eq!(b.read(0xd000, 0), 0x22);

    // General purpose DMA to the second bank of video memory.
    b.write(0xc000, 0x5a, 0);
    b.write(0xff4f, 1, 0);
    for (r, v) in [(0xff51, 0xc0), (0xff52, 0), (0xff53, 0x80), (0xff54, 0), (0xff55, 0)] {
        b.write(r, v, 0);
    }
    assert_eq!((b.read(0x8000, 0), b.stall, b.read(0xff55, 0)), (0x5a, 32, 0xff));
    b.write(0xff4f, 0, 0);
    assert_eq!(b.read(0x8000, 0), 0);

    // Sprite DMA.
    b.write(0xff46, 0xc0, 0);
    assert_eq!(b.read(0xfe00, 0), 0x5a);
}

#[test]
fn the_original_has_no_colour_registers() {
    let mut b = bus(false);
    b.write(0xff70, 2, 0);
    b.write(0xff4d, 1, 0);
    assert_eq!((b.read(0xff70, 0), b.read(0xff4d, 0)), (0xff, 0xff));
    assert!(!b.switch_speed(0));
}

#[test]
fn joypad() {
    use lift_runtime::{Button, Input};
    let mut b = bus(false);
    b.write(0xff00, 0x10, 0);
    b.write(0xff0f, 0, 0);
    let mut input = Input::default();
    input.press(Button::Start);
    input.press(Button::Left);
    b.set_input(input);
    assert_eq!((b.read(0xff00, 0), b.read(0xff0f, 0) & 16), (0xd7, 16));
    b.write(0xff00, 0x20, 0);
    assert_eq!(b.read(0xff00, 0), 0xed);
}
