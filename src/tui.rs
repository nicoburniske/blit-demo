use blit::{Sides, StrSource, Ui, Widget, state};
use blit_tui::{
    TuiContext,
    color::Color,
    layout::{Align, Sizing, flex},
    text::{Text, TextAttributes},
    widgets::{
        block::{Block, Border, BorderStyle, Title, TitlePosition},
        text_input::{TextInput, TextInputResponse, TextInputState},
    },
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

    fn section<'a>(
        title: &'a str,
        note: impl Into<StrSource<'a>>,
        content: impl Widget<Self> + 'a,
    ) -> impl Widget<Self> + 'a {
        let note = note.into();
        move |ui: Ui<'_, Self>| {
            let mut panel = ui
                .clip(0)
                .layout(flex::column().align(Align::Stretch))
                .pad(Sides::xy(2, 1));
            // the border runs right up to a title, so each gets a space on both sides
            panel.insert(
                Block::new()
                    .background(color(Tone::Surface))
                    .border(Border::new(color(Tone::Border)).style(BorderStyle::Single))
                    .title(
                        Title::new(format_args!(" {title} "))
                            .color(color(Tone::Text))
                            .attributes(TextAttributes::BOLD),
                    )
                    .title(
                        Title::new(format_args!(" {note} "))
                            .color(color(Tone::Dim))
                            .position(TitlePosition::TopRight),
                    ),
            );
            panel
                .child()
                .item(flex::item().height(Sizing::grow()))
                .clip(0)
                .build(content);
        }
    }

    fn fill(tone: Tone) -> impl Widget<Self, state::Insert> {
        Block::new().background(color(tone))
    }

    fn text<'a>(text: impl Into<StrSource<'a>>, tone: Tone, bold: bool) -> impl Widget<Self, state::Insert> + 'a {
        let attributes = if bold {
            TextAttributes::BOLD
        } else {
            TextAttributes::NONE
        };
        Text::new(text).color(color(tone)).attributes(attributes)
    }

    fn text_input<'a>(
        state: &'a mut TextInputState,
        placeholder: &'a str,
    ) -> impl Widget<Self, Response = TextInputResponse> + 'a {
        TextInput::new(state)
            .placeholder(placeholder)
            .color(color(Tone::Text))
            .placeholder_color(color(Tone::Dim))
            .selection_background(color(Tone::Raised))
            .cursor_background(color(Tone::Accent))
    }
}

fn color(tone: Tone) -> Color {
    let [r, g, b] = tone.rgb();
    Color::Rgb(r, g, b)
}
