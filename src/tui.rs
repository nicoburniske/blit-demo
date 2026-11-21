use blit::{Clip, Sides, Ui, Widget, state};
use blit_layout::{Align, Sizing, flex};
use blit_tui::{
    BoundsClip, TuiContext,
    color::Color,
    text::{Text, TextAttributes},
    widgets::block::{Block, Border, BorderStyle, Title, TitlePosition},
};

use crate::{Platform, Tone};

impl Platform for TuiContext {
    const COL: i32 = 1;
    const ROW: i32 = 1;
    const CONTROL: i32 = 3;

    fn panel(background: Tone, border: Tone) -> impl Widget<Self, state::Insert> {
        Block::new()
            .background(color(background))
            .border(Border::new(color(border)).style(BorderStyle::Single))
    }

    fn section<'a>(title: &'a str, note: &'a str, content: impl Widget<Self> + 'a) -> impl Widget<Self> + 'a {
        move |ui: Ui<'_, Self>| {
            // the border runs right up to a title, so each gets a space on both sides
            let scratch = ui.scratch();
            let mut padded_title = scratch.slice::<u8>(title.len() + 2);
            padded_title.push(b' ');
            padded_title.extend(title.bytes());
            padded_title.push(b' ');
            let mut padded_note = scratch.slice::<u8>(note.len() + 2);
            padded_note.push(b' ');
            padded_note.extend(note.bytes());
            padded_note.push(b' ');
            let title = std::str::from_utf8(&padded_title).unwrap();
            let note = std::str::from_utf8(&padded_note).unwrap();

            let mut panel = ui
                .clip(BoundsClip)
                .layout(flex::column().align(Align::Stretch))
                .pad(Sides::xy(2, 1));
            panel.insert(
                Block::new()
                    .background(color(Tone::Surface))
                    .border(Border::new(color(Tone::Border)).style(BorderStyle::Single))
                    .title(
                        Title::new(title)
                            .color(color(Tone::Text))
                            .attributes(TextAttributes::BOLD),
                    )
                    .title(
                        Title::new(note)
                            .color(color(Tone::Dim))
                            .position(TitlePosition::TopRight),
                    ),
            );
            panel
                .child()
                .item(flex::item().height(Sizing::grow()))
                .clip(BoundsClip)
                .build(content);
        }
    }

    fn fill(tone: Tone) -> impl Widget<Self, state::Insert> {
        Block::new().background(color(tone))
    }

    fn text(text: &str, tone: Tone, bold: bool) -> impl Widget<Self, state::Insert> + '_ {
        let attributes = if bold {
            TextAttributes::BOLD
        } else {
            TextAttributes::NONE
        };
        Text::new(text).color(color(tone)).attributes(attributes)
    }

    fn clip() -> impl Clip<Self> {
        BoundsClip
    }
}

fn color(tone: Tone) -> Color {
    let [r, g, b] = tone.rgb();
    Color::Rgb(r, g, b)
}
