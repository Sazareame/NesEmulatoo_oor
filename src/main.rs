mod bus;
mod cpu;
mod nese;
mod rom;

use cpu::Cpu;
fn main() {
  let mut cpu = Cpu::load_test_rom("/home/sazareame/code/rs/nes/nestest.nes");
  cpu.run();
}
