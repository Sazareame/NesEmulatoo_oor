use crate::rom;
pub struct NesBus {
  internal_ram: [u8; 0x0800],
  sram: [u8; 0x2000],
  rom: Vec<u8>,
  banks: [usize; 8],
}

impl NesBus {
  pub fn load_rom(path: &str) -> Self {
    let rom_info = rom::RomInfo::load_from_rom(path).unwrap();
    rom_info.print_info();

    let mut banks = [0; 8];
    let mirror_start = rom_info.prg_size & 2;

    banks[4] = 0;
    banks[5] = 0x2000;
    banks[6] = mirror_start;
    banks[7] = mirror_start + 0x2000;

    Self {
      internal_ram: [0; 0x0800],
      sram: [0; 0x2000],
      rom: rom_info.load_rom(),
      banks,
    }
  }
  pub fn cpu_read(&self, addr: u16) -> u8 {
    // highest 3 bits
    match addr >> 13 {
      // [0x0000, 0x2000] => internal ram, 3 mirrors of 0x0000-0x07ff
      0 => self.internal_ram[(addr & 0x07ff) as usize],
      1 => unimplemented!("PPU regs"),
      2 => unimplemented!("APU regs"),
      // [0x6000, 0x8000] => SRAM
      3 => self.sram[(addr & 0x1fff) as usize],
      // [0x8000, 0xffff] => ROM, load from banks
      4..=7 => self.rom[self.banks[(addr >> 13) as usize] + (addr & 0x1fff) as usize],
      _ => panic!("invalid address"),
    }
  }
  pub fn cpu_write(&mut self, addr: u16, val: u8) {
    match addr >> 13 {
      // [0x0000, 0x2000] => internal ram, 3 mirrors of 0x0000-0x07ff
      0 => self.internal_ram[(addr & 0x07ff) as usize] = val,
      1 => unimplemented!("PPU regs"),
      2 => unimplemented!("APU regs"),
      // [0x6000, 0x8000] => SRAM
      3 => self.sram[(addr & 0x1fff) as usize] = val,
      // [0x8000, 0xffff] => ROM, load from banks
      4..=7 => panic!("write to PRG-ROM"),
      _ => panic!("invalid address"),
    }
  }
}
