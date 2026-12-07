use crate::game::Proximity;

#[derive(Clone, Copy)]
pub struct GuiPalette {
  pub background: u32,
  pub surface: u32,
  pub surface_elevated: u32,
  pub foreground: u32,
  pub muted: u32,
  pub accent: u32,
  pub cold: u32,
  pub warm: u32,
  pub hot: u32,
  pub win: u32,
}

impl GuiPalette {
  pub fn new(dark: bool) -> Self {
    if dark {
      // Deep Abyss
      Self {
        background: 0x060B14,
        surface: 0x0C1526,
        surface_elevated: 0x121F38,
        foreground: 0xE6F4FF,
        muted: 0x7A98B8,
        accent: 0x00E5FF,
        cold: 0x38BDF8,
        warm: 0xFFB300,
        hot: 0xFF2A6D,
        win: 0x00F59B,
      }
    } else {
      // Arctic Sonar
      Self {
        background: 0xEEF5FC,
        surface: 0xFFFFFF,
        surface_elevated: 0xF4F9FF,
        foreground: 0x0D1F33,
        muted: 0x526D8A,
        accent: 0x0066CC,
        cold: 0x0284C7,
        warm: 0xD97706,
        hot: 0xDC2626,
        win: 0x059669,
      }
    }
  }

  pub fn proximity_color(self, proximity: Proximity) -> u32 {
    match proximity {
      Proximity::Ready => self.accent,
      Proximity::Cold => self.cold,
      Proximity::Warm => self.warm,
      Proximity::Hot => self.hot,
      Proximity::Win => self.win,
    }
  }
}

pub const fn with_alpha(hex: u32, alpha: u8) -> u32 {
  (hex << 8) | (alpha as u32)
}

pub const fn border_subtle(accent: u32) -> u32 {
  with_alpha(accent, 0x2E) // ~0.18
}

pub const fn border_strong(accent: u32) -> u32 {
  with_alpha(accent, 0x6B) // ~0.42
}

pub const fn accent_soft(accent: u32) -> u32 {
  with_alpha(accent, 0x22) // ~0.13
}
