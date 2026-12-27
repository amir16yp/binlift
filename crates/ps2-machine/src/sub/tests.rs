use super::*;

/// Start the modules of the disc that `PS2_DISC` names, as a console does.
/// Skipped without one: the modules are Sony's and cannot be kept here.
#[test]
fn modules_of_a_disc_start() {
    let Ok(path) = std::env::var("PS2_DISC") else { return };
    let mut disc = crate::iop::open_disc(std::path::Path::new(&path)).unwrap();
    let collected = lift_ps2::irx::collect(&mut disc).expect("a disc with a replacement of the boot ROM");
    let linked = collected.link().unwrap();
    for m in &linked.modules {
        eprintln!("{:08x} {:08x} {}", m.base, m.base + m.size, m.name);
    }
    eprintln!("boot: {:?}", collected.boot);
    // Then the drivers that games load themselves, as far as the disc has them.
    let mut boot = collected.boot.clone();
    for name in ["SIO2MAN", "MCMAN", "MCSERV", "PADMAN", "LIBSD", "SDRDRV"] {
        boot.push(name.into());
    }
    let mut sub = Sub::new(linked, &boot, Program::default());
    sub.disc = Some(disc);
    sub.devices.insert(0, std::env::temp_dir().join("binlift-test-card.ps2"));
    sub.devices.pads[0] = Some(Pad { buttons: 0xffff, sticks: [128; 4] });
    for _ in 0..200 {
        sub.run(100_000);
        if sub.stopped || sub.booted() {
            break;
        }
    }
    eprintln!("booted: {}, at {:#010x}, {} instructions", sub.booted(), sub.cpu.pc, sub.interpreted);
    eprintln!("still to start: {:?}", sub.waiting());
    assert!(sub.booted() && !sub.stopped, "the console did not start");
    let flag = sub.kernel.vblank_event as i32;
    assert!(flag > 0, "no event flag for vertical blanks: {flag}");
}
