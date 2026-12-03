#[derive(Clone, Copy)]
pub struct GuiPalette {
  pub background: u32,
  pub foreground: u32,
  pub surface: u32,
  pub muted: u32,
  pub accent: u32,
  pub border: u32,
  pub disabled_surface: u32,
  pub disabled_foreground: u32,
}

impl GuiPalette {
  pub fn new(dark: bool) -> Self {
    if dark {
      Self {
        background: 0x181a20,
        foreground: 0xffffff,
        surface: 0x222431,
        muted: 0xb8c0cc,
        accent: 0xa78bfa,
        border: 0x454052,
        disabled_surface: 0x30313e,
        disabled_foreground: 0xffffff,
      }
    } else {
      Self {
        background: 0xf5f7fb,
        foreground: 0x172033,
        surface: 0xffffff,
        muted: 0x596579,
        accent: 0x6d5bd0,
        border: 0xd8d2ed,
        disabled_surface: 0xe2e8f0,
        disabled_foreground: 0x64748b,
      }
    }
  }
}

pub const PRIMARY: u32 = 0x365d9d;
pub const LIGHT_TITLE_COLORS: [u32; 4] = [0x6d28d9, 0x1d4ed8, 0x0f766e, 0xbe185d];

pub fn title_wave_color(dark: bool, wave: i16) -> u32 {
  let brightness = if wave < 12 {
    70 + wave * 15
  } else {
    250 - (wave - 12) * 15
  } as u8;
  if dark {
    ((brightness as u32) << 16) | ((brightness as u32) << 8) | 0xff
  } else {
    LIGHT_TITLE_COLORS[(wave as usize / 6) % LIGHT_TITLE_COLORS.len()]
  }
}
