## 任天堂FC/NES/红白机/小霸王学习机模拟器
基本上使用纯rust实现，音频以及图形库暂定采用rust-sdl2 crate，如果不行立马滑跪改用C SDL2 + libc crate，应该也不赖。
### 进度
- ROM加载 -> 初步
- 6502CPU模拟 -> 已通过nestest测试（包含非法指令）
### TODO
- PPU初步实现
- CPU时钟周期，同步
- APU

## Nintendo NES Emulator
The emulator will be implemented entirely in Rust. For audio and graphics, I plan to use the rust-sdl2 crate. If that doesn’t work out, I shall switch to using C immediately, which should still be feasible.
### Progress
- ROM loading -> preliminary
- 6502 CPU emulation -> nestest passed, including illegal instrcutions
### TODO
- initial PPU implementation
- CPU cycle-level timing and synchronization
- APU