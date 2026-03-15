// https://www.nesdev.org/wiki/NES_2.0

use crate::nese::{RomError, RomErrorType};
use std::fs;

use std::fs::File;
use std::io::{self, BufWriter, Write};

fn write_hex_per_line(data: &Vec<u8>, path: &str) -> io::Result<()> {
  let file = File::create(path)?;
  let mut writer = BufWriter::new(file);

  for byte in data {
    writeln!(writer, "{:02X}", byte)?;
  }

  Ok(())
}
pub struct RomInfo {
  pub prg_size: usize,
  pub chr_size: usize,
  // D3..D0 of Flags 6 and Flags 7
  pub flags: u8,
  pub mapper_number: u16,
  pub prg_rom: Vec<u8>,
  // TODO
}

impl RomInfo {
  pub fn load_from_rom(path: &str) -> Result<Self, RomError> {
    let data = fs::read(path).map_err(|_| RomErrorType::CouldNotRead)?;
    if data[0..4] != [b'N', b'E', b'S', 0x1a] {
      return Err(RomErrorType::InvalidFile.into());
    }
    let prg_size_lsb = data[4];
    let chr_size_lsb = data[5];

    let flags6 = data[6];
    let flags7 = data[7];
    let flags8 = data[8];
    let prg_chr_size_msb = data[9];

    let flags = (flags6 << 4) | (flags7 & 0x0f);
    let mapper_number =
      ((((flags6 & 0xf0) >> 4) | (flags7 & 0xf0)) as u16) | (((flags8 & 0xf) as u16) << 8);

    let prg_size = if (prg_chr_size_msb & 0x0f) == 0x0f {
      let exp = (prg_size_lsb >> 2) as usize;
      (((prg_size_lsb & 0x3) * 2 + 1) as usize) << exp
    } else {
      ((((prg_chr_size_msb & 0x0f) as usize) << 8) | (prg_size_lsb as usize)) * 0x4000
    };

    let chr_size = if (prg_chr_size_msb & 0xf0) == 0xf0 {
      let exp = (chr_size_lsb >> 2) as usize;
      (((chr_size_lsb & 0x3) * 2 + 1) as usize) << exp
    } else {
      ((((prg_chr_size_msb & 0xf0) as usize) << 4) | (chr_size_lsb as usize)) * 0x2000
    };

    // skip Trainer Area if it presents
    let prg_rom_start = if flags & 0x40 == 0 { 16 } else { 16 + 512 };

    let mut prg_rom = Vec::with_capacity(prg_size);
    prg_rom.extend_from_slice(&data[prg_rom_start..prg_rom_start + prg_size]);

    // write_hex_per_line(&prg_rom, "/home/sazareame/code/rs/nes/prg_rom.out").unwrap();

    Ok(Self {
      prg_size,
      chr_size,
      flags,
      mapper_number,
      prg_rom,
    })
  }

  pub fn load_rom(self) -> Vec<u8> {
    self.prg_rom
  }

  pub fn print_info(&self) {
    println!("PRG-ROM size: {} bytes", self.prg_size);
    println!("CHR-ROM size: {} bytes", self.chr_size);
    println!(
      "Arrangement: {}",
      if self.flags & 0x10 == 0 {
        "Vertical"
      } else {
        "Horizontal"
      }
    );
    println!(
      "Memory Present: {}",
      if self.flags & 0x20 == 0 {
        "False"
      } else {
        "True"
      }
    );
    println!(
      "Trainer: {}",
      if self.flags & 0x40 == 0 {
        "False"
      } else {
        "True"
      }
    );
    println!(
      "Alternative Nametables: {}",
      if self.flags & 0x80 == 0 {
        "False"
      } else {
        "True"
      }
    );
    println!(
      "Console Type: {}",
      match self.flags & 0x03 {
        0 => "NES/Family Computer",
        1 => "Vs. System",
        2 => "Playchoice 10",
        3 => "Extended Console Type",
        _ => unreachable!("only 2 bits flag"),
      }
    );
    println!("Identifier: {}", self.flags & 0x0c);
  }
}

#[cfg(test)]
mod rom_test {
  use super::*;

  #[test]
  fn test_load_rom() {
    let rom_info = RomInfo::load_from_rom("/home/sazareame/code/rs/nes/nestest.nes").unwrap();
    rom_info.print_info();
  }
}
