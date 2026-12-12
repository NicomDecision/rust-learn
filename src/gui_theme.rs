use crate::game::Proximity;
use gpui_kit::{
  Image, ImageFormat, ImageSource, Img, ObjectFit, RenderImage, Styled, StyledImage, SvgRenderer,
  img, px,
};
use std::sync::{Arc, OnceLock};

#[derive(Clone, Copy)]
pub enum StatEmoji {
  Wins,
  Played,
  Rate,
  Best,
}

impl StatEmoji {
  /// Bundled Twemoji SVGs, rasterized to a colored image by GPUI.
  pub fn svg(self) -> &'static [u8] {
    match self {
      StatEmoji::Wins => include_bytes!("../assets/emoji/check.svg"),
      StatEmoji::Played => include_bytes!("../assets/emoji/target.svg"),
      StatEmoji::Rate => include_bytes!("../assets/emoji/hundred.svg"),
      StatEmoji::Best => include_bytes!("../assets/emoji/medal.svg"),
    }
  }

  fn render_image(self) -> &'static Arc<RenderImage> {
    static WINS: OnceLock<Arc<RenderImage>> = OnceLock::new();
    static PLAYED: OnceLock<Arc<RenderImage>> = OnceLock::new();
    static RATE: OnceLock<Arc<RenderImage>> = OnceLock::new();
    static BEST: OnceLock<Arc<RenderImage>> = OnceLock::new();

    let slot = match self {
      StatEmoji::Wins => &WINS,
      StatEmoji::Played => &PLAYED,
      StatEmoji::Rate => &RATE,
      StatEmoji::Best => &BEST,
    };
    slot.get_or_init(|| {
      // GPUI's Svg element paints only an alpha mask (monochrome); rasterize
      // the Twemoji SVG to a colored image so the emoji keeps its colors.
      Image::from_bytes(ImageFormat::Svg, self.svg().to_vec())
        .to_image_data(SvgRenderer::new(Arc::new(())))
        .expect("stat emoji SVG must rasterize")
    })
  }
}

pub fn stat_emoji(kind: StatEmoji, size: f32) -> Img {
  img(ImageSource::Render(kind.render_image().clone()))
    .object_fit(ObjectFit::Contain)
    .flex_shrink_0()
    .w(px(size))
    .h(px(size))
}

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

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn stat_emoji_assets_are_svg() {
    for kind in [
      StatEmoji::Wins,
      StatEmoji::Played,
      StatEmoji::Rate,
      StatEmoji::Best,
    ] {
      assert!(kind.svg().starts_with(b"<svg"));
    }
  }

  #[test]
  fn stat_emoji_rasterizes_in_color() {
    for kind in [
      StatEmoji::Wins,
      StatEmoji::Played,
      StatEmoji::Rate,
      StatEmoji::Best,
    ] {
      let image = kind.render_image();
      let size = image.size(0);
      assert!(
        size.width.0 > 0 && size.height.0 > 0,
        "rasterized size is zero"
      );
      let bytes = image.as_bytes(0).expect("emoji frame data");
      assert!(!bytes.is_empty());

      // Twemoji fills are colored; a correct render produces more than one
      // distinct BGRA pixel (a blank or alpha-mask frame would not).
      let mut distinct = std::collections::HashSet::new();
      for px in bytes.as_chunks::<4>().0 {
        distinct.insert((px[0], px[1], px[2], px[3]));
        if distinct.len() > 1 {
          break;
        }
      }
      assert!(distinct.len() > 1, "emoji rasterized as a flat/blank frame");
    }
  }
}
