//! The ARM7TDMI is ARMv4 plus Thumb and nothing else; it has no instruction
//! definitions of its own. A later core lists its extra layers in front of
//! these two.

use lift_arm::{ArmCpu, ArmV4, ThumbV1};
use lift_core::Isa;

pub static ARM7TDMI: ArmCpu = ArmCpu { isa: Isa::Arm7tdmi, layers: &[&ThumbV1, &ArmV4] };

#[cfg(test)]
mod tests;
