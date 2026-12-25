//! The styles that live in files of their own.
use crate::{
    constellation::Constellation,
    focus::Focus,
    kinetic::*,
    king::King,
    liquid::LiquidMetal,
    messages::Messages,
    poster::Poster,
    studio::*,
    styles::{Show, Style},
};

pub fn make(s: Style) -> Option<Box<dyn Show>> {
    Some(match s {
        Style::Kinetic => Box::new(Kinetic::default()),
        Style::Poster => Box::new(Poster::new(false)),
        Style::Focus => Box::new(Focus::new()),
        Style::Liquid => Box::new(Liquid::default()),
        Style::Code => Box::new(Code::default()),
        Style::Web => Box::new(Web::default()),
        Style::Branches => Box::new(Branches::default()),
        Style::Atelier => Box::new(Atelier::default()),
        Style::Handwritten => Box::new(Pen::new(false)),
        Style::Neon => Box::new(Pen::new(true)),
        Style::Constellation => Box::new(Constellation::default()),
        Style::Messages => Box::new(Messages::default()),
        Style::King => Box::new(King::default()),
        Style::LiquidMetal => Box::new(LiquidMetal::default()),
        _ => return None,
    })
}
