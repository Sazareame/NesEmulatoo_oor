// https://www.nesdev.org/wiki/CPU
// https://www.nesdev.org/wiki/Instruction_reference
// https://www.nesdev.org/wiki/CPU_registers
// https://github.com/ivop/fake6502/tree/master

use crate::bus::NesBus;

const C: u8 = 0b00000001;
const Z: u8 = 0b00000010;
const I: u8 = 0b00000100;
const D: u8 = 0b00001000;
const V: u8 = 0b01000000;
const S: u8 = 0b10000000;

macro_rules! i_cmp {
  ($name:ident, $reg:ident) => {
    fn $name(&mut self) -> u8 {
      let m = self.read1(self.addr);
      let res = self.$reg.wrapping_sub(m);
      self.set(C, self.$reg >= m);
      self.set(Z, res == 0);
      self.set(S, res & 0x80 != 0);
      0
    }
  };
}
macro_rules! i_inc {
  ($name:ident, $reg:ident) => {
    fn $name(&mut self) -> u8 {
      // avoid panic in debug mode
      self.$reg = self.$reg.wrapping_add(1);
      self.update_zsf(self.$reg);
      0
    }
  };
}
macro_rules! i_dec {
  ($name:ident, $reg:ident) => {
    fn $name(&mut self) -> u8 {
      // avoid panic in debug mode
      self.$reg = self.$reg.wrapping_sub(1);
      self.update_zsf(self.$reg);
      0
    }
  };
}
macro_rules! i_bit {
  ($name:ident, $op:tt) => {
    fn $name(&mut self) -> u8 {
      let m = self.read1(self.addr);
      self.a = self.a $op m;
      self.update_zsf(self.a);
      1
    }
  };
}
macro_rules! i_ld {
  ($name:ident, $reg:ident) => {
    fn $name(&mut self) -> u8 {
      self.$reg = self.read1(self.addr);
      self.update_zsf(self.$reg);
      1
    }
  };
}
macro_rules! i_st {
  ($name:ident, $reg:ident) => {
    fn $name(&mut self) -> u8 {
      self.write(self.addr, self.$reg);
      0
    }
  };
}
macro_rules! i_trans {
  ($name:ident, $src:ident, $dst:ident) => {
    fn $name(&mut self) -> u8 {
      self.$dst = self.$src;
      self.update_zsf(self.$dst);
      0
    }
  };
}
macro_rules! i_flag {
  ($name:ident, $flag:expr, $cond:expr) => {
    fn $name(&mut self) -> u8 {
      self.set($flag, $cond);
      0
    }
  };
}
macro_rules! i_branch {
  ($name:ident, $flag:ident, $expect:expr) => {
    fn $name(&mut self) -> u8 {
      if self.$flag() == $expect {
        self.pc = self.addr;
      }
      0
    }
  };
}

pub struct Cpu {
  // accumulator x, indexes x and y, pc, stack pointer s and status reg p
  a: u8,
  x: u8,
  y: u8,
  s: u8,
  p: u8,
  pc: u16,
  // runtime
  addr: u16,
  cycles: u64,
  // hardware
  bus: NesBus,
}

// IO
impl Cpu {
  // read one byte and then interpret it as 2 bytes, for rust's nice type system
  #[inline(always)]
  fn read(&self, addr: u16) -> u16 {
    self.bus.cpu_read(addr) as u16
  }
  #[inline(always)]
  fn read1(&self, addr: u16) -> u8 {
    self.bus.cpu_read(addr)
  }
  // Read 1 B at *addr* as low 8 bits, then read 1B at *addr + 1* as high 8 bits.
  // If *addr* is *pc*, the caller should add *pc* by *2*
  #[inline(always)]
  fn read2(&self, addr: u16) -> u16 {
    let m = self.bus.cpu_read(addr) as u16;
    m | ((self.bus.cpu_read(addr.wrapping_add(1)) as u16) << 8)
  }
  #[inline(always)]
  fn read2_zp(&self, addr: u16) -> u16 {
    let m = self.bus.cpu_read(addr) as u16;
    m | (((self.bus.cpu_read((addr + 1) & 0xff)) as u16) << 8)
  }
  #[inline(always)]
  fn write(&mut self, addr: u16, val: u8) {
    self.bus.cpu_write(addr, val);
  }
}

// utils
impl Cpu {
  #[inline(always)]
  fn push(&mut self, val: u8) {
    // stack start from 0x0100
    self.write(0x0100 + self.s as u16, val);
    self.s = self.s.wrapping_sub(1);
  }
  #[inline(always)]
  fn pop(&mut self) -> u8 {
    self.s = self.s.wrapping_add(1);
    self.read1(0x0100 + self.s as u16)
  }
  #[inline(always)]
  fn set(&mut self, flag: u8, cond: bool) {
    if cond {
      self.p |= flag;
    } else {
      self.p &= !flag;
    }
  }
  #[inline(always)]
  fn zf(&self) -> u8 {
    (self.p >> 1) & 0x1
  }
  #[inline(always)]
  fn sf(&self) -> u8 {
    (self.p >> 7) & 0x1
  }
  #[inline(always)]
  fn update_zsf(&mut self, v: u8) {
    self.set(Z, v == 0);
    self.set(S, v & 0x80 != 0);
  }
  #[inline(always)]
  fn cf(&self) -> u8 {
    self.p & 0x1
  }
  #[inline(always)]
  fn vf(&self) -> u8 {
    (self.p >> 6) & 0x1
  }
}

// https://www.nesdev.org/wiki/CPU_addressing_modes
// addressing mode, return value denotes page crossing
impl Cpu {
  fn imm(&mut self) -> u8 {
    self.addr = self.pc;
    self.pc += 1;
    0
  }
  fn imp(&mut self) -> u8 {
    0
  }
  fn acc(&mut self) -> u8 {
    0
  }
  fn zp0(&mut self) -> u8 {
    self.addr = self.read(self.pc);
    self.pc += 1;
    0
  }
  fn zpx(&mut self) -> u8 {
    self.addr = (self.read(self.pc) + self.x as u16) & 0xff;
    self.pc += 1;
    0
  }
  fn zpy(&mut self) -> u8 {
    self.addr = (self.read(self.pc) + self.y as u16) & 0xff;
    self.pc += 1;
    0
  }
  fn abx(&mut self) -> u8 {
    let base_addr = self.read2(self.pc);
    // 16bit wrapping
    self.addr = base_addr.wrapping_add(self.x as u16);
    self.pc += 2;
    if base_addr & 0xff00 == self.addr & 0xff00 {
      0
    } else {
      1
    }
  }
  fn aby(&mut self) -> u8 {
    let base_addr = self.read2(self.pc);
    // 16bit wrapping
    self.addr = base_addr.wrapping_add(self.y as u16);
    self.pc += 2;
    if base_addr & 0xff00 == self.addr & 0xff00 {
      0
    } else {
      1
    }
  }
  fn abs(&mut self) -> u8 {
    // 16bit wrapping
    self.addr = self.read2(self.pc);
    self.pc += 2;
    0
  }
  fn ind(&mut self) -> u8 {
    let addr1 = self.read2(self.pc);
    // This is a hardware bug in real 6502.
    // Address bus only increase low 8 bits, wrapping around boundary.
    let addr2 = (addr1 & 0xff00) | ((addr1 + 1) & 0x00ff);
    self.addr = self.read(addr1) | (self.read(addr2) << 8);
    self.pc += 2;
    0
  }
  fn izx(&mut self) -> u8 {
    let base_addr = (self.read(self.pc) + self.x as u16) & 0xff;
    self.addr = self.read2_zp(base_addr);
    self.pc += 1;
    0
  }
  fn izy(&mut self) -> u8 {
    let mut base_addr = self.read(self.pc);
    base_addr = self.read2_zp(base_addr);
    // 16bit wrapping
    self.addr = base_addr.wrapping_add(self.y as u16);
    self.pc += 1;
    if base_addr & 0xff00 == self.addr & 0xff00 {
      0
    } else {
      1
    }
  }
  fn rel(&mut self) -> u8 {
    let offset = self.read1(self.pc) as i8;
    self.pc += 1;
    self.addr = self.pc.wrapping_add(offset as u16);
    0
  }
}

// ins https://www.nesdev.org/wiki/Instruction_reference
impl Cpu {
  i_ld!(lda, a);
  i_ld!(ldx, x);
  i_ld!(ldy, y);
  i_st!(sta, a);
  i_st!(stx, x);
  i_st!(sty, y);
  i_bit!(and, &);
  i_bit!(ora, |);
  i_bit!(eor, ^);
  i_inc!(inx, x);
  i_inc!(iny, y);
  i_dec!(dex, x);
  i_dec!(dey, y);
  i_trans!(tax, a, x);
  i_trans!(txa, x, a);
  i_trans!(tay, a, y);
  i_trans!(tya, y, a);
  i_trans!(tsx, s, x);
  fn txs(&mut self) -> u8 {
    // Do not affect flags.
    self.s = self.x;
    0
  }
  i_flag!(clc, C, false);
  i_flag!(cld, D, false);
  i_flag!(clv, V, false);
  i_flag!(cli, I, false);
  i_flag!(sec, C, true);
  i_flag!(sed, D, true);
  i_flag!(sei, I, true);
  fn adc(&mut self) -> u8 {
    let src = self.read(self.addr);
    let res16 = self.a as u16 + src + self.cf() as u16;
    self.set(C, res16 > 0x00ff);
    let res8 = res16 as u8;
    self.set(V, (res8 ^ self.a) & (res8 ^ src as u8) & 0x80 != 0);
    self.a = res8;
    self.update_zsf(self.a);
    1
  }
  fn sbc(&mut self) -> u8 {
    let src = self.read1(self.addr);
    // add by complement: A - m - ~C = A + ~m + C
    let res16 = self.a as u16 + !src as u16 + self.cf() as u16;
    self.set(C, res16 > 0x00ff);
    let res8 = res16 as u8;
    self.set(V, (res8 ^ self.a) & (!src ^ res8) & 0x80 != 0);
    self.a = res8;
    self.update_zsf(self.a);
    1
  }
  fn inc(&mut self) -> u8 {
    let mut m = self.read1(self.addr);
    m = m.wrapping_add(1);
    self.write(self.addr, m);
    self.update_zsf(m);
    0
  }
  fn dec(&mut self) -> u8 {
    // No overflow
    let mut m = self.read1(self.addr);
    m = m.wrapping_sub(1);
    self.write(self.addr, m);
    self.update_zsf(m);
    0
  }
  fn cmp(&mut self) -> u8 {
    let m = self.read1(self.addr);
    let res = self.a.wrapping_sub(m);
    self.set(C, self.a >= m);
    self.set(Z, res == 0);
    self.set(S, res & 0x80 != 0);
    1
  }
  i_cmp!(cpx, x);
  i_cmp!(cpy, y);
  fn bit(&mut self) -> u8 {
    let m = self.read1(self.addr);
    self.set(Z, self.a & m == 0);
    self.set(S, (m >> 7) & 1 == 1);
    self.set(V, (m >> 6) & 1 == 1);
    0
  }
  fn asla(&mut self) -> u8 {
    self.set(C, self.a >> 7 == 1);
    self.a <<= 1;
    self.update_zsf(self.a);
    0
  }
  fn asl(&mut self) -> u8 {
    let mut m = self.read1(self.addr);
    self.set(C, m >> 7 == 1);
    m <<= 1;
    self.write(self.addr, m);
    self.update_zsf(m);
    0
  }
  fn lsra(&mut self) -> u8 {
    self.set(C, self.a & 0x1 == 1);
    self.a >>= 1;
    self.update_zsf(self.a);
    0
  }
  fn lsr(&mut self) -> u8 {
    let mut m = self.read1(self.addr);
    self.set(C, m & 0x1 == 1);
    m >>= 1;
    self.write(self.addr, m);
    self.update_zsf(m);
    0
  }
  fn rola(&mut self) -> u8 {
    let mut tmp = self.a as u16;
    tmp <<= 1;
    if self.cf() == 1 {
      tmp |= 0x1;
    }
    self.set(C, tmp > 0x00ff);
    self.a = tmp as u8;
    self.update_zsf(self.a);
    0
  }
  fn rol(&mut self) -> u8 {
    let mut m = self.read(self.addr);
    m <<= 1;
    if self.cf() == 1 {
      m |= 0x1;
    }
    self.set(C, m > 0x00ff);
    self.write(self.addr, m as u8);
    self.update_zsf(m as u8);
    0
  }
  fn rora(&mut self) -> u8 {
    let mut tmp = self.a as u16;
    if self.cf() == 1 {
      tmp |= 0x0100;
    }
    self.set(C, tmp & 1 == 1);
    tmp >>= 1;
    self.a = tmp as u8;
    self.update_zsf(self.a);
    0
  }
  fn ror(&mut self) -> u8 {
    let mut m = self.read(self.addr);
    if self.cf() == 1 {
      m |= 0x0100;
    }
    self.set(C, m & 1 == 1);
    m >>= 1;
    self.write(self.addr, m as u8);
    self.update_zsf(m as u8);
    0
  }
  fn pha(&mut self) -> u8 {
    self.push(self.a);
    0
  }
  fn pla(&mut self) -> u8 {
    self.a = self.pop();
    self.update_zsf(self.a);
    0
  }
  fn php(&mut self) -> u8 {
    // push NV11DIZC flags
    self.write(0x0100 + self.s as u16, self.p | 0b00110000);
    self.s = self.s.wrapping_sub(1);
    0
  }
  fn plp(&mut self) -> u8 {
    self.s = self.s.wrapping_add(1);
    // ignore bit4 and bit5
    let bit45 = self.p & 0b00110000;
    // TODO: flag I is delayed 1 instruction
    self.p = self.read1(0x0100 + self.s as u16) & 0b11001111;
    self.p |= bit45;
    0
  }
  fn jmp(&mut self) -> u8 {
    self.pc = self.addr;
    0
  }
  // branch ins return 0, additional cycles are added inside function
  i_branch!(beq, zf, 1);
  i_branch!(bne, zf, 0);
  i_branch!(bcs, cf, 1);
  i_branch!(bcc, cf, 0);
  i_branch!(bmi, sf, 1);
  i_branch!(bpl, sf, 0);
  i_branch!(bvs, vf, 1);
  i_branch!(bvc, vf, 0);
  fn jsr(&mut self) -> u8 {
    self.pc -= 1;
    self.push((self.pc >> 8) as u8);
    self.push(self.pc as u8);
    self.pc = self.addr;
    0
  }
  fn rts(&mut self) -> u8 {
    self.pc = self.pop() as u16;
    self.pc |= (self.pop() as u16) << 8;
    self.pc += 1;
    0
  }
  fn nop(&mut self) -> u8 {
    0
  }
  fn rti(&mut self) -> u8 {
    // flag I changes immediately
    // ignore bit4 and bit5
    let bit45 = self.p & 0b00110000;
    self.p = self.pop() & 0b11001111;
    self.p |= bit45;
    self.pc = self.pop() as u16;
    self.pc |= (self.pop() as u16) << 8;
    0
  }
  fn brk(&mut self) -> u8 {
    self.pc += 1;
    self.push((self.pc >> 8) as u8);
    self.push(self.pc as u8);
    self.push(self.p | 0b00110000);
    self.pc = self.read2(0xfffe);
    0
  }
  fn kil(&mut self) -> u8 {
    unimplemented!("kil");
  }
  fn slo(&mut self) -> u8 {
    let mut m = self.read1(self.addr);
    self.set(C, m >> 7 == 1);
    m <<= 1;
    self.write(self.addr, m);
    self.a |= m;
    self.update_zsf(self.a);
    0
  }
  fn anc(&mut self) -> u8 {
    self.a &= self.read1(self.addr);
    self.update_zsf(self.a);
    self.set(C, self.sf() != 0);
    0
  }
  fn rla(&mut self) -> u8 {
    let mut m = self.read(self.addr);
    m <<= 1;
    if self.cf() == 1 {
      m |= 0x1;
    }
    self.set(C, m > 0x00ff);
    let res8 = m as u8;
    self.write(self.addr, res8);
    self.a &= res8;
    self.update_zsf(self.a);
    0
  }
  fn sre(&mut self) -> u8 {
    let mut m = self.read1(self.addr);
    self.set(C, m & 1 == 1);
    m >>= 1;
    self.write(self.addr, m);
    self.a ^= m;
    self.update_zsf(self.a);
    0
  }
  fn alr(&mut self) -> u8 {
    self.a &= self.read1(self.addr);
    self.set(C, self.a & 0x1 == 1);
    self.a >>= 1;
    self.update_zsf(self.a);
    0
  }
  fn rra(&mut self) -> u8 {
    let mut m = self.read(self.addr);
    if self.cf() == 1 {
      m |= 0x0100;
    }
    self.set(C, m & 1 == 1);
    m >>= 1;
    self.write(self.addr, m as u8);

    let res16 = self.a as u16 + m + self.cf() as u16;
    self.set(C, res16 > 0x00ff);
    let res8 = res16 as u8;
    self.set(V, (res8 ^ self.a) & (res8 ^ m as u8) & 0x80 != 0);
    self.a = res8;
    self.update_zsf(self.a);
    0
  }
  fn arr(&mut self) -> u8 {
    self.a &= self.read1(self.addr);
    self.a = (self.a >> 1) | (self.cf() << 7);
    self.update_zsf(self.a);
    self.set(C, self.a >> 6 == 1);
    self.set(V, (self.a >> 5) ^ (self.a >> 6) == 1);
    0
  }
  fn sax(&mut self) -> u8 {
    self.write(self.addr, self.a & self.x);
    0
  }
  fn xaa(&mut self) -> u8 {
    // unstable
    self.a = self.x & self.read1(self.addr);
    self.update_zsf(self.a);
    0
  }
  fn ahx(&mut self) -> u8 {
    // unstable
    let h = ((self.addr >> 8) as u8).wrapping_add(1);
    self.write(self.addr, self.a & self.x & h);
    0
  }
  fn tas(&mut self) -> u8 {
    // unstable
    self.s = self.a & self.x;
    let h = ((self.addr >> 8) as u8).wrapping_add(1);
    self.write(self.addr, self.s & h);
    0
  }
  fn shy(&mut self) -> u8 {
    let h = ((self.addr >> 8) as u8).wrapping_add(1);
    self.write(self.addr, self.y & h);
    0
  }
  fn shx(&mut self) -> u8 {
    let h = ((self.addr >> 8) as u8).wrapping_add(1);
    self.write(self.addr, self.x & h);
    0
  }
  fn lax(&mut self) -> u8 {
    self.a = self.read1(self.addr);
    self.x = self.a;
    self.update_zsf(self.x);
    1
  }
  fn las(&mut self) -> u8 {
    self.s = self.read1(self.addr) & self.s;
    self.x = self.s;
    self.a = self.s;
    self.update_zsf(self.a);
    1
  }
  fn dcp(&mut self) -> u8 {
    let mut m = self.read1(self.addr);
    m = m.wrapping_sub(1);
    self.write(self.addr, m);
    let res = self.a.wrapping_sub(m);
    self.set(C, self.a >= m);
    self.set(Z, res == 0);
    self.set(S, res & 0x80 != 0);
    0
  }
  fn axs(&mut self) -> u8 {
    let tmp = (self.a & self.x) as u16 - self.read(self.addr);
    self.x = tmp as u8;
    self.update_zsf(self.x);
    self.set(C, tmp & 0x8000 == 0);
    0
  }
  fn isc(&mut self) -> u8 {
    let mut m = self.read1(self.addr);
    m = m.wrapping_add(1);
    self.write(self.addr, m);
    let res16 = self.a as u16 + !m as u16 + self.cf() as u16;
    self.set(C, res16 > 0x00ff);
    let res8 = res16 as u8;
    self.set(V, (res8 ^ self.a) & (!m ^ self.a) & 0x80 != 0);
    self.a = res8;
    self.update_zsf(self.a);
    0
  }
}

impl Cpu {
  pub fn load_test_rom(rom_path: &str) -> Self {
    let bus = NesBus::load_rom(rom_path);
    let mut cpu = Self {
      a: 0,
      x: 0,
      y: 0,
      s: 0,
      p: 0,
      pc: 0x0,
      addr: 0x0,
      cycles: 0,
      bus,
    };
    cpu.reset();
    cpu
  }
  pub fn run(&mut self) {
    let mut step: u64 = 1;
    loop {
      if step == 8000 {
        std::hint::black_box(1 + 1);
      }
      self.step();
      step += 1;
      // std::thread::sleep(std::time::Duration::from_millis(200));
    }
  }
  fn reset(&mut self) {
    self.s = 0xfd;
    // self.p = 0b00110100;
    self.p = 0b00100100;
    // self.pc = self.read2(0xfffc);
    self.pc = 0xc000;
    self.cycles = 7;
  }
  fn print_state(&mut self, name: &str) {
    println!(
      "ins: {}, pc: {:#06X}, A: {:#06X}, X: {:#06X}, Y:{:#06X}, S: {:#06X}, P: {:#06X}",
      name, self.pc, self.a, self.x, self.y, self.s, self.p
    );
  }

  pub fn step(&mut self) {
    let opcode = self.read1(self.pc);
    self.pc += 1;
    let ins = &OPCODES[opcode as usize];
    // self.print_state(ins.name);
    let crossed = (ins.addr)(self);
    let should_penalty = (ins.ins)(self);
    self.cycles += (ins.cycle + (crossed & should_penalty)) as u64;
  }
}

struct OpCode {
  name: &'static str,
  addr: fn(&mut Cpu) -> u8,
  ins: fn(&mut Cpu) -> u8,
  cycle: u8,
}

const fn opcode(
  name: &'static str,
  addr: fn(&mut Cpu) -> u8,
  ins: fn(&mut Cpu) -> u8,
  cycle: u8,
) -> OpCode {
  OpCode {
    name,
    addr,
    ins,
    cycle,
  }
}

// https://www.oxyron.de/html/opcodes02.html
pub static OPCODES: [OpCode; 256] = [
  // 0x00-0x0F
  opcode("BRK", Cpu::imp, Cpu::brk, 7),  // 0x00
  opcode("ORA", Cpu::izx, Cpu::ora, 6),  // 0x01 (Indirect,X)
  opcode("KIL", Cpu::imp, Cpu::kil, 2),  // 0x02 (JAM/HLT - 非法指令，CPU挂起)
  opcode("SLO", Cpu::izx, Cpu::slo, 8),  // 0x03 (ASL+ORA，非法)
  opcode("NOP", Cpu::zp0, Cpu::nop, 3),  // 0x04 (SKB - 跳过字节，非法)
  opcode("ORA", Cpu::zp0, Cpu::ora, 3),  // 0x05 (Zero Page)
  opcode("ASL", Cpu::zp0, Cpu::asl, 5),  // 0x06 (Zero Page)
  opcode("SLO", Cpu::zp0, Cpu::slo, 5),  // 0x07 (ASL+ORA，非法)
  opcode("PHP", Cpu::imp, Cpu::php, 3),  // 0x08
  opcode("ORA", Cpu::imm, Cpu::ora, 2),  // 0x09 (Immediate)
  opcode("ASL", Cpu::imp, Cpu::asla, 2), // 0x0A (Accumulator)
  opcode("ANC", Cpu::imm, Cpu::anc, 2),  // 0x0B (AND+Carry，非法)
  opcode("NOP", Cpu::abs, Cpu::nop, 4),  // 0x0C (SKW - 跳过字，非法)
  opcode("ORA", Cpu::abs, Cpu::ora, 4),  // 0x0D (Absolute)
  opcode("ASL", Cpu::abs, Cpu::asl, 6),  // 0x0E (Absolute)
  opcode("SLO", Cpu::abs, Cpu::slo, 6),  // 0x0F (ASL+ORA，非法)
  // 0x10-0x1F
  opcode("BPL", Cpu::rel, Cpu::bpl, 2), // 0x10 (Branch +/-)
  opcode("ORA", Cpu::izy, Cpu::ora, 5), // 0x11 (Indirect,Y) *+1 if page crossed
  opcode("KIL", Cpu::imp, Cpu::kil, 2), // 0x12 (JAM)
  opcode("SLO", Cpu::izy, Cpu::slo, 8), // 0x13 (ASL+ORA，非法)
  opcode("NOP", Cpu::zpx, Cpu::nop, 4), // 0x14 (SKB，非法)
  opcode("ORA", Cpu::zpx, Cpu::ora, 4), // 0x15 (Zero Page,X)
  opcode("ASL", Cpu::zpx, Cpu::asl, 6), // 0x16 (Zero Page,X)
  opcode("SLO", Cpu::zpx, Cpu::slo, 6), // 0x17 (ASL+ORA，非法)
  opcode("CLC", Cpu::imp, Cpu::clc, 2), // 0x18
  opcode("ORA", Cpu::aby, Cpu::ora, 4), // 0x19 (Absolute,Y) *+1 if page crossed
  opcode("NOP", Cpu::imp, Cpu::nop, 2), // 0x1A (NOP，非法)
  opcode("SLO", Cpu::aby, Cpu::slo, 7), // 0x1B (ASL+ORA，非法)
  opcode("NOP", Cpu::abx, Cpu::nop, 4), // 0x1C (SKW，非法) *+1 if page crossed
  opcode("ORA", Cpu::abx, Cpu::ora, 4), // 0x1D (Absolute,X) *+1 if page crossed
  opcode("ASL", Cpu::abx, Cpu::asl, 7), // 0x1E (Absolute,X)
  opcode("SLO", Cpu::abx, Cpu::slo, 7), // 0x1F (ASL+ORA，非法)
  // 0x20-0x2F
  opcode("JSR", Cpu::abs, Cpu::jsr, 6),  // 0x20 (Absolute)
  opcode("AND", Cpu::izx, Cpu::and, 6),  // 0x21 (Indirect,X)
  opcode("KIL", Cpu::imp, Cpu::kil, 2),  // 0x22 (JAM)
  opcode("RLA", Cpu::izx, Cpu::rla, 8),  // 0x23 (ROL+AND，非法)
  opcode("BIT", Cpu::zp0, Cpu::bit, 3),  // 0x24 (Zero Page)
  opcode("AND", Cpu::zp0, Cpu::and, 3),  // 0x25 (Zero Page)
  opcode("ROL", Cpu::zp0, Cpu::rol, 5),  // 0x26 (Zero Page)
  opcode("RLA", Cpu::zp0, Cpu::rla, 5),  // 0x27 (ROL+AND，非法)
  opcode("PLP", Cpu::imp, Cpu::plp, 4),  // 0x28
  opcode("AND", Cpu::imm, Cpu::and, 2),  // 0x29 (Immediate)
  opcode("ROL", Cpu::imp, Cpu::rola, 2), // 0x2A (Accumulator)
  opcode("ANC", Cpu::imm, Cpu::anc, 2),  // 0x2B (AND+Carry，非法)
  opcode("BIT", Cpu::abs, Cpu::bit, 4),  // 0x2C (Absolute)
  opcode("AND", Cpu::abs, Cpu::and, 4),  // 0x2D (Absolute)
  opcode("ROL", Cpu::abs, Cpu::rol, 6),  // 0x2E (Absolute)
  opcode("RLA", Cpu::abs, Cpu::rla, 6),  // 0x2F (ROL+AND，非法)
  // 0x30-0x3F
  opcode("BMI", Cpu::rel, Cpu::bmi, 2), // 0x30
  opcode("AND", Cpu::izy, Cpu::and, 5), // 0x31 (Indirect,Y) *+1 if page crossed
  opcode("KIL", Cpu::imp, Cpu::kil, 2), // 0x32 (JAM)
  opcode("RLA", Cpu::izy, Cpu::rla, 8), // 0x33 (ROL+AND，非法)
  opcode("NOP", Cpu::zpx, Cpu::nop, 4), // 0x34 (SKB，非法)
  opcode("AND", Cpu::zpx, Cpu::and, 4), // 0x35 (Zero Page,X)
  opcode("ROL", Cpu::zpx, Cpu::rol, 6), // 0x36 (Zero Page,X)
  opcode("RLA", Cpu::zpx, Cpu::rla, 6), // 0x37 (ROL+AND，非法)
  opcode("SEC", Cpu::imp, Cpu::sec, 2), // 0x38
  opcode("AND", Cpu::aby, Cpu::and, 4), // 0x39 (Absolute,Y) *+1 if page crossed
  opcode("NOP", Cpu::imp, Cpu::nop, 2), // 0x3A (NOP，非法)
  opcode("RLA", Cpu::aby, Cpu::rla, 7), // 0x3B (ROL+AND，非法)
  opcode("NOP", Cpu::abx, Cpu::nop, 4), // 0x3C (SKW，非法) *+1 if page crossed
  opcode("AND", Cpu::abx, Cpu::and, 4), // 0x3D (Absolute,X) *+1 if page crossed
  opcode("ROL", Cpu::abx, Cpu::rol, 7), // 0x3E (Absolute,X)
  opcode("RLA", Cpu::abx, Cpu::rla, 7), // 0x3F (ROL+AND，非法)
  // 0x40-0x4F
  opcode("RTI", Cpu::imp, Cpu::rti, 6),  // 0x40
  opcode("EOR", Cpu::izx, Cpu::eor, 6),  // 0x41 (Indirect,X)
  opcode("KIL", Cpu::imp, Cpu::kil, 2),  // 0x42 (JAM)
  opcode("SRE", Cpu::izx, Cpu::sre, 8),  // 0x43 (LSR+EOR，非法，又称LSE)
  opcode("NOP", Cpu::zp0, Cpu::nop, 3),  // 0x44 (SKB，非法)
  opcode("EOR", Cpu::zp0, Cpu::eor, 3),  // 0x45 (Zero Page)
  opcode("LSR", Cpu::zp0, Cpu::lsr, 5),  // 0x46 (Zero Page)
  opcode("SRE", Cpu::zp0, Cpu::sre, 5),  // 0x47 (LSR+EOR，非法)
  opcode("PHA", Cpu::imp, Cpu::pha, 3),  // 0x48
  opcode("EOR", Cpu::imm, Cpu::eor, 2),  // 0x49 (Immediate)
  opcode("LSR", Cpu::imp, Cpu::lsra, 2), // 0x4A (Accumulator)
  opcode("ALR", Cpu::imm, Cpu::alr, 2),  // 0x4B (AND+LSR，非法)
  opcode("JMP", Cpu::abs, Cpu::jmp, 3),  // 0x4C (Absolute)
  opcode("EOR", Cpu::abs, Cpu::eor, 4),  // 0x4D (Absolute)
  opcode("LSR", Cpu::abs, Cpu::lsr, 6),  // 0x4E (Absolute)
  opcode("SRE", Cpu::abs, Cpu::sre, 6),  // 0x4F (LSR+EOR，非法)
  // 0x50-0x5F
  opcode("BVC", Cpu::rel, Cpu::bvc, 2), // 0x50
  opcode("EOR", Cpu::izy, Cpu::eor, 5), // 0x51 (Indirect,Y) *+1 if page crossed
  opcode("KIL", Cpu::imp, Cpu::kil, 2), // 0x52 (JAM)
  opcode("SRE", Cpu::izy, Cpu::sre, 8), // 0x53 (LSR+EOR，非法)
  opcode("NOP", Cpu::zpx, Cpu::nop, 4), // 0x54 (SKB，非法)
  opcode("EOR", Cpu::zpx, Cpu::eor, 4), // 0x55 (Zero Page,X)
  opcode("LSR", Cpu::zpx, Cpu::lsr, 6), // 0x56 (Zero Page,X)
  opcode("SRE", Cpu::zpx, Cpu::sre, 6), // 0x57 (LSR+EOR，非法)
  opcode("CLI", Cpu::imp, Cpu::cli, 2), // 0x58
  opcode("EOR", Cpu::aby, Cpu::eor, 4), // 0x59 (Absolute,Y) *+1 if page crossed
  opcode("NOP", Cpu::imp, Cpu::nop, 2), // 0x5A (NOP，非法)
  opcode("SRE", Cpu::aby, Cpu::sre, 7), // 0x5B (LSR+EOR，非法)
  opcode("NOP", Cpu::abx, Cpu::nop, 4), // 0x5C (SKW，非法) *+1 if page crossed
  opcode("EOR", Cpu::abx, Cpu::eor, 4), // 0x5D (Absolute,X) *+1 if page crossed
  opcode("LSR", Cpu::abx, Cpu::lsr, 7), // 0x5E (Absolute,X)
  opcode("SRE", Cpu::abx, Cpu::sre, 7), // 0x5F (LSR+EOR，非法)
  // 0x60-0x6F
  opcode("RTS", Cpu::imp, Cpu::rts, 6),  // 0x60
  opcode("ADC", Cpu::izx, Cpu::adc, 6),  // 0x61 (Indirect,X)
  opcode("KIL", Cpu::imp, Cpu::kil, 2),  // 0x62 (JAM)
  opcode("RRA", Cpu::izx, Cpu::rra, 8),  // 0x63 (ROR+ADC，非法)
  opcode("NOP", Cpu::zp0, Cpu::nop, 3),  // 0x64 (SKB，非法)
  opcode("ADC", Cpu::zp0, Cpu::adc, 3),  // 0x65 (Zero Page)
  opcode("ROR", Cpu::zp0, Cpu::ror, 5),  // 0x66 (Zero Page)
  opcode("RRA", Cpu::zp0, Cpu::rra, 5),  // 0x67 (ROR+ADC，非法)
  opcode("PLA", Cpu::imp, Cpu::pla, 4),  // 0x68
  opcode("ADC", Cpu::imm, Cpu::adc, 2),  // 0x69 (Immediate)
  opcode("ROR", Cpu::imp, Cpu::rora, 2), // 0x6A (Accumulator)
  opcode("ARR", Cpu::imm, Cpu::arr, 2),  // 0x6B (AND+ROR，非法)
  opcode("JMP", Cpu::ind, Cpu::jmp, 5),  // 0x6C (Indirect)
  opcode("ADC", Cpu::abs, Cpu::adc, 4),  // 0x6D (Absolute)
  opcode("ROR", Cpu::abs, Cpu::ror, 6),  // 0x6E (Absolute)
  opcode("RRA", Cpu::abs, Cpu::rra, 6),  // 0x6F (ROR+ADC，非法)
  // 0x70-0x7F
  opcode("BVS", Cpu::rel, Cpu::bvs, 2), // 0x70
  opcode("ADC", Cpu::izy, Cpu::adc, 5), // 0x71 (Indirect,Y) *+1 if page crossed
  opcode("KIL", Cpu::imp, Cpu::kil, 2), // 0x72 (JAM)
  opcode("RRA", Cpu::izy, Cpu::rra, 8), // 0x73 (ROR+ADC，非法)
  opcode("NOP", Cpu::zpx, Cpu::nop, 4), // 0x74 (SKB，非法)
  opcode("ADC", Cpu::zpx, Cpu::adc, 4), // 0x75 (Zero Page,X)
  opcode("ROR", Cpu::zpx, Cpu::ror, 6), // 0x76 (Zero Page,X)
  opcode("RRA", Cpu::zpx, Cpu::rra, 6), // 0x77 (ROR+ADC，非法)
  opcode("SEI", Cpu::imp, Cpu::sei, 2), // 0x78
  opcode("ADC", Cpu::aby, Cpu::adc, 4), // 0x79 (Absolute,Y) *+1 if page crossed
  opcode("NOP", Cpu::imp, Cpu::nop, 2), // 0x7A (NOP，非法)
  opcode("RRA", Cpu::aby, Cpu::rra, 7), // 0x7B (ROR+ADC，非法)
  opcode("NOP", Cpu::abx, Cpu::nop, 4), // 0x7C (SKW，非法) *+1 if page crossed
  opcode("ADC", Cpu::abx, Cpu::adc, 4), // 0x7D (Absolute,X) *+1 if page crossed
  opcode("ROR", Cpu::abx, Cpu::ror, 7), // 0x7E (Absolute,X)
  opcode("RRA", Cpu::abx, Cpu::rra, 7), // 0x7F (ROR+ADC，非法)
  // 0x80-0x8F
  opcode("NOP", Cpu::imm, Cpu::nop, 2), // 0x80 (SKB，非法)
  opcode("STA", Cpu::izx, Cpu::sta, 6), // 0x81 (Indirect,X)
  opcode("NOP", Cpu::imm, Cpu::nop, 2), // 0x82 (SKB，非法)
  opcode("SAX", Cpu::izx, Cpu::sax, 6), // 0x83 (Store A AND X，非法，又称AXS)
  opcode("STY", Cpu::zp0, Cpu::sty, 3), // 0x84 (Zero Page)
  opcode("STA", Cpu::zp0, Cpu::sta, 3), // 0x85 (Zero Page)
  opcode("STX", Cpu::zp0, Cpu::stx, 3), // 0x86 (Zero Page)
  opcode("SAX", Cpu::zp0, Cpu::sax, 3), // 0x87 (Store A AND X，非法)
  opcode("DEY", Cpu::imp, Cpu::dey, 2), // 0x88
  opcode("NOP", Cpu::imm, Cpu::nop, 2), // 0x89 (SKB，非法)
  opcode("TXA", Cpu::imp, Cpu::txa, 2), // 0x8A
  opcode("XAA", Cpu::imm, Cpu::xaa, 2), // 0x8B (TXA+AND，不稳定非法指令)
  opcode("STY", Cpu::abs, Cpu::sty, 4), // 0x8C (Absolute)
  opcode("STA", Cpu::abs, Cpu::sta, 4), // 0x8D (Absolute)
  opcode("STX", Cpu::abs, Cpu::stx, 4), // 0x8E (Absolute)
  opcode("SAX", Cpu::abs, Cpu::sax, 4), // 0x8F (Store A AND X，非法)
  // 0x90-0x9F
  opcode("BCC", Cpu::rel, Cpu::bcc, 2), // 0x90
  opcode("STA", Cpu::izy, Cpu::sta, 6), // 0x91 (Indirect,Y)
  opcode("KIL", Cpu::imp, Cpu::kil, 2), // 0x92 (JAM)
  opcode("AHX", Cpu::izy, Cpu::ahx, 6), // 0x93 (Store A AND X AND High byte，不稳定非法指令)
  opcode("STY", Cpu::zpx, Cpu::sty, 4), // 0x94 (Zero Page,X)
  opcode("STA", Cpu::zpx, Cpu::sta, 4), // 0x95 (Zero Page,X)
  opcode("STX", Cpu::zpy, Cpu::stx, 4), // 0x96 (Zero Page,Y)
  opcode("SAX", Cpu::zpy, Cpu::sax, 4), // 0x97 (Store A AND X，非法)
  opcode("TYA", Cpu::imp, Cpu::tya, 2), // 0x98
  opcode("STA", Cpu::aby, Cpu::sta, 5), // 0x99 (Absolute,Y)
  opcode("TXS", Cpu::imp, Cpu::txs, 2), // 0x9A
  opcode("TAS", Cpu::aby, Cpu::tas, 5), // 0x9B (Store A AND X AND S，不稳定非法指令)
  opcode("SHY", Cpu::abx, Cpu::shy, 5), // 0x9C (Store Y AND High byte，不稳定非法指令)
  opcode("STA", Cpu::abx, Cpu::sta, 5), // 0x9D (Absolute,X)
  opcode("SHX", Cpu::aby, Cpu::shx, 5), // 0x9E (Store X AND High byte，不稳定非法指令)
  opcode("AHX", Cpu::aby, Cpu::ahx, 5), // 0x9F (Store A AND X AND High byte，不稳定)
  // 0xA0-0xAF
  opcode("LDY", Cpu::imm, Cpu::ldy, 2), // 0xA0 (Immediate)
  opcode("LDA", Cpu::izx, Cpu::lda, 6), // 0xA1 (Indirect,X)
  opcode("LDX", Cpu::imm, Cpu::ldx, 2), // 0xA2 (Immediate)
  opcode("LAX", Cpu::izx, Cpu::lax, 6), // 0xA3 (Load A and X，非法)
  opcode("LDY", Cpu::zp0, Cpu::ldy, 3), // 0xA4 (Zero Page)
  opcode("LDA", Cpu::zp0, Cpu::lda, 3), // 0xA5 (Zero Page)
  opcode("LDX", Cpu::zp0, Cpu::ldx, 3), // 0xA6 (Zero Page)
  opcode("LAX", Cpu::zp0, Cpu::lax, 3), // 0xA7 (Load A and X，非法)
  opcode("TAY", Cpu::imp, Cpu::tay, 2), // 0xA8
  opcode("LDA", Cpu::imm, Cpu::lda, 2), // 0xA9 (Immediate)
  opcode("TAX", Cpu::imp, Cpu::tax, 2), // 0xAA
  opcode("LAX", Cpu::imm, Cpu::lax, 2), // 0xAB (LAX Immediate，不稳定非法指令)
  opcode("LDY", Cpu::abs, Cpu::ldy, 4), // 0xAC (Absolute)
  opcode("LDA", Cpu::abs, Cpu::lda, 4), // 0xAD (Absolute)
  opcode("LDX", Cpu::abs, Cpu::ldx, 4), // 0xAE (Absolute)
  opcode("LAX", Cpu::abs, Cpu::lax, 4), // 0xAF (Load A and X，非法)
  // 0xB0-0xBF
  opcode("BCS", Cpu::rel, Cpu::bcs, 2), // 0xB0
  opcode("LDA", Cpu::izy, Cpu::lda, 5), // 0xB1 (Indirect,Y) *+1 if page crossed
  opcode("KIL", Cpu::imp, Cpu::kil, 2), // 0xB2 (JAM)
  opcode("LAX", Cpu::izy, Cpu::lax, 5), // 0xB3 (Load A and X，非法) *+1 if page crossed
  opcode("LDY", Cpu::zpx, Cpu::ldy, 4), // 0xB4 (Zero Page,X)
  opcode("LDA", Cpu::zpx, Cpu::lda, 4), // 0xB5 (Zero Page,X)
  opcode("LDX", Cpu::zpy, Cpu::ldx, 4), // 0xB6 (Zero Page,Y)
  opcode("LAX", Cpu::zpy, Cpu::lax, 4), // 0xB7 (Load A and X，非法)
  opcode("CLV", Cpu::imp, Cpu::clv, 2), // 0xB8
  opcode("LDA", Cpu::aby, Cpu::lda, 4), // 0xB9 (Absolute,Y) *+1 if page crossed
  opcode("TSX", Cpu::imp, Cpu::tsx, 2), // 0xBA
  opcode("LAS", Cpu::aby, Cpu::las, 4), // 0xBB (Load A,X,S，不稳定非法指令)
  opcode("LDY", Cpu::abx, Cpu::ldy, 4), // 0xBC (Absolute,X) *+1 if page crossed
  opcode("LDA", Cpu::abx, Cpu::lda, 4), // 0xBD (Absolute,X) *+1 if page crossed
  opcode("LDX", Cpu::aby, Cpu::ldx, 4), // 0xBE (Absolute,Y) *+1 if page crossed
  opcode("LAX", Cpu::aby, Cpu::lax, 4), // 0xBF (Load A and X，非法) *+1 if page crossed
  // 0xC0-0xCF
  opcode("CPY", Cpu::imm, Cpu::cpy, 2), // 0xC0 (Immediate)
  opcode("CMP", Cpu::izx, Cpu::cmp, 6), // 0xC1 (Indirect,X)
  opcode("NOP", Cpu::imm, Cpu::nop, 2), // 0xC2 (SKB，非法)
  opcode("DCP", Cpu::izx, Cpu::dcp, 8), // 0xC3 (DEC+CMP，非法，又称DCM)
  opcode("CPY", Cpu::zp0, Cpu::cpy, 3), // 0xC4 (Zero Page)
  opcode("CMP", Cpu::zp0, Cpu::cmp, 3), // 0xC5 (Zero Page)
  opcode("DEC", Cpu::zp0, Cpu::dec, 5), // 0xC6 (Zero Page)
  opcode("DCP", Cpu::zp0, Cpu::dcp, 5), // 0xC7 (DEC+CMP，非法)
  opcode("INY", Cpu::imp, Cpu::iny, 2), // 0xC8
  opcode("CMP", Cpu::imm, Cpu::cmp, 2), // 0xC9 (Immediate)
  opcode("DEX", Cpu::imp, Cpu::dex, 2), // 0xCA
  opcode("AXS", Cpu::imm, Cpu::axs, 2), // 0xCB (A AND X - Imm -> X，又称SBX)
  opcode("CPY", Cpu::abs, Cpu::cpy, 4), // 0xCC (Absolute)
  opcode("CMP", Cpu::abs, Cpu::cmp, 4), // 0xCD (Absolute)
  opcode("DEC", Cpu::abs, Cpu::dec, 6), // 0xCE (Absolute)
  opcode("DCP", Cpu::abs, Cpu::dcp, 6), // 0xCF (DEC+CMP，非法)
  // 0xD0-0xDF
  opcode("BNE", Cpu::rel, Cpu::bne, 2), // 0xD0
  opcode("CMP", Cpu::izy, Cpu::cmp, 5), // 0xD1 (Indirect,Y) *+1 if page crossed
  opcode("KIL", Cpu::imp, Cpu::kil, 2), // 0xD2 (JAM)
  opcode("DCP", Cpu::izy, Cpu::dcp, 8), // 0xD3 (DEC+CMP，非法)
  opcode("NOP", Cpu::zpx, Cpu::nop, 4), // 0xD4 (SKB，非法)
  opcode("CMP", Cpu::zpx, Cpu::cmp, 4), // 0xD5 (Zero Page,X)
  opcode("DEC", Cpu::zpx, Cpu::dec, 6), // 0xD6 (Zero Page,X)
  opcode("DCP", Cpu::zpx, Cpu::dcp, 6), // 0xD7 (DEC+CMP，非法)
  opcode("CLD", Cpu::imp, Cpu::cld, 2), // 0xD8
  opcode("CMP", Cpu::aby, Cpu::cmp, 4), // 0xD9 (Absolute,Y) *+1 if page crossed
  opcode("NOP", Cpu::imp, Cpu::nop, 2), // 0xDA (NOP，非法)
  opcode("DCP", Cpu::aby, Cpu::dcp, 7), // 0xDB (DEC+CMP，非法)
  opcode("NOP", Cpu::abx, Cpu::nop, 4), // 0xDC (SKW，非法) *+1 if page crossed
  opcode("CMP", Cpu::abx, Cpu::cmp, 4), // 0xDD (Absolute,X) *+1 if page crossed
  opcode("DEC", Cpu::abx, Cpu::dec, 7), // 0xDE (Absolute,X)
  opcode("DCP", Cpu::abx, Cpu::dcp, 7), // 0xDF (DEC+CMP，非法)
  // 0xE0-0xEF
  opcode("CPX", Cpu::imm, Cpu::cpx, 2),  // 0xE0 (Immediate)
  opcode("SBC", Cpu::izx, Cpu::sbc, 6),  // 0xE1 (Indirect,X)
  opcode("NOP", Cpu::imm, Cpu::nop, 2),  // 0xE2 (SKB，非法)
  opcode("ISC", Cpu::izx, Cpu::isc, 8),  // 0xE3 (INC+SBC，非法，又称INS)
  opcode("CPX", Cpu::zp0, Cpu::cpx, 3),  // 0xE4 (Zero Page)
  opcode("SBC", Cpu::zp0, Cpu::sbc, 3),  // 0xE5 (Zero Page)
  opcode("INC", Cpu::zp0, Cpu::inc, 5),  // 0xE6 (Zero Page)
  opcode("ISC", Cpu::zp0, Cpu::isc, 5),  // 0xE7 (INC+SBC，非法)
  opcode("INX", Cpu::imp, Cpu::inx, 2),  // 0xE8
  opcode("SBC", Cpu::imm, Cpu::sbc, 2),  // 0xE9 (Immediate)
  opcode("NOP", Cpu::imp, Cpu::nop, 2),  // 0xEA (官方NOP)
  opcode("USBC", Cpu::imm, Cpu::sbc, 2), // 0xEB (SBC Immediate，等效于E9，非法)
  opcode("CPX", Cpu::abs, Cpu::cpx, 4),  // 0xEC (Absolute)
  opcode("SBC", Cpu::abs, Cpu::sbc, 4),  // 0xED (Absolute)
  opcode("INC", Cpu::abs, Cpu::inc, 6),  // 0xEE (Absolute)
  opcode("ISC", Cpu::abs, Cpu::isc, 6),  // 0xEF (INC+SBC，非法)
  // 0xF0-0xFF
  opcode("BEQ", Cpu::rel, Cpu::beq, 2), // 0xF0
  opcode("SBC", Cpu::izy, Cpu::sbc, 5), // 0xF1 (Indirect,Y) *+1 if page crossed
  opcode("KIL", Cpu::imp, Cpu::kil, 2), // 0xF2 (JAM)
  opcode("ISC", Cpu::izy, Cpu::isc, 8), // 0xF3 (INC+SBC，非法)
  opcode("NOP", Cpu::zpx, Cpu::nop, 4), // 0xF4 (SKB，非法)
  opcode("SBC", Cpu::zpx, Cpu::sbc, 4), // 0xF5 (Zero Page,X)
  opcode("INC", Cpu::zpx, Cpu::inc, 6), // 0xF6 (Zero Page,X)
  opcode("ISC", Cpu::zpx, Cpu::isc, 6), // 0xF7 (INC+SBC，非法)
  opcode("SED", Cpu::imp, Cpu::sed, 2), // 0xF8
  opcode("SBC", Cpu::aby, Cpu::sbc, 4), // 0xF9 (Absolute,Y) *+1 if page crossed
  opcode("NOP", Cpu::imp, Cpu::nop, 2), // 0xFA (NOP，非法)
  opcode("ISC", Cpu::aby, Cpu::isc, 7), // 0xFB (INC+SBC，非法)
  opcode("NOP", Cpu::abx, Cpu::nop, 4), // 0xFC (SKW，非法) *+1 if page crossed
  opcode("SBC", Cpu::abx, Cpu::sbc, 4), // 0xFD (Absolute,X) *+1 if page crossed
  opcode("INC", Cpu::abx, Cpu::inc, 7), // 0xFE (Absolute,X)
  opcode("ISC", Cpu::abx, Cpu::isc, 7), // 0xFF (INC+SBC，非法)
];

#[cfg(test)]
mod test_cpu {
  use super::*;
  use regex::Regex;
  use std::io::{BufRead, BufReader};

  #[test]
  fn main_test() {
    let testlog = std::fs::File::open("/home/sazareame/code/rs/nes/nestest.log").unwrap();
    let lines = BufReader::new(testlog).lines();
    let re = Regex::new(r"^([0-9A-F]{4}).*A:([0-9A-F]{2}) X:([0-9A-F]{2}) Y:([0-9A-F]{2}) P:([0-9A-F]{2}) SP:([0-9A-F]{2})").unwrap();

    let mut cpu = Cpu::load_test_rom("/home/sazareame/code/rs/nes/nestest.nes");

    let mut step: u64 = 1;

    for line in lines {
      let line = line.unwrap();
      let caps = re.captures(&line).unwrap();
      let pc = u16::from_str_radix(&caps[1], 16).unwrap();
      let a = u8::from_str_radix(&caps[2], 16).unwrap();
      let x = u8::from_str_radix(&caps[3], 16).unwrap();
      let y = u8::from_str_radix(&caps[4], 16).unwrap();
      let p = u8::from_str_radix(&caps[5], 16).unwrap();
      let s = u8::from_str_radix(&caps[6], 16).unwrap();

      assert_eq!(cpu.pc, pc, "step {}, pc at {:#0X}, val: {:#0X}, expected: {:#0X}", step, pc, cpu.pc, pc);
      assert_eq!(cpu.a, a,   "step {}, A at {:#0X}, val: {:#0X}, expected: {:#0X}", step, pc, cpu.a, a);
      assert_eq!(cpu.x, x,   "step {}, X at {:#0X}, val: {:#0X}, expected: {:#0X}", step, pc, cpu.x, x);
      assert_eq!(cpu.y, y,   "step {}, Y at {:#0X}, val: {:#0X}, expected: {:#0X}", step, pc, cpu.y, y);
      assert_eq!(cpu.p, p,   "step {}, P at {:#0X}, val: {:#0X}, expected: {:#0X}", step, pc, cpu.p, p);
      assert_eq!(cpu.s, s,   "step {}, S at {:#0X}, val: {:#0X}, expected: {:#0X}", step, pc, cpu.s, s);

      cpu.step();
      step += 1;
      // This test ends up at step 8981, where cpu writes to APU regs.
      if step == 8981 {
        break;
      }
    }
  }
}
