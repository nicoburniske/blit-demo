use std::sync::Arc;

use blit::{Clip, LogicalRect, Paint, Sides, Ui, Widget, state};
use blit_cpu::{Renderer, Scanline, VecBuffer, Xrgb8888};
use blit_desktop::{DesktopContext, GraphicsBackend, GraphicsError};
use blit_gui::{
    clip::BoundsClip,
    color::Color,
    image::{ImageData, ImageHandle},
    rectangle::{FrameRectangle, Rectangle},
    style::{Border, BorderRadius, GradientStop, LinearGradient},
    text::{
        FontId, FrameText, Text, TextStyle,
        system::{FontStack, TextConfig, TextSystem},
    },
};
use blit_layout::{Align, Justify, Sizing, flex};
use blit_text::{Family, FontData};

use crate::{Platform, Tone};

impl<G> Platform for DesktopContext<G>
where
    G: GraphicsBackend + Paint<FrameRectangle> + Paint<FrameText>,
{
    const COL: f32 = 9.5;
    const ROW: f32 = 19.5;
    const CONTROL: f32 = 34.0;

    fn panel(background: Tone, border: Tone) -> impl Widget<Self, state::Insert> {
        let base = background.rgb();
        let (wash, rim) = if border == Tone::Accent {
            (0.09, mix(ACCENT, LIGHT, 0.25))
        } else {
            (0.05, mix(border.rgb(), ACCENT, 0.45))
        };
        Shade {
            stops: [mix(base, border.rgb(), wash), base],
            angle: 90.0,
            border: Some([rim, mix(border.rgb(), DARK, 0.5)]),
            radius: 2.0,
        }
    }

    fn section<'a>(title: &'a str, note: &'a str, content: impl Widget<Self> + 'a) -> impl Widget<Self> + 'a {
        move |ui: Ui<'_, Self>| {
            let mut panel = ui
                .clip(BoundsClip)
                .layout(flex::column().gap(Self::rows(0.6)).align(Align::Stretch))
                .pad(Sides::xy(Self::cols(2.0), Self::rows(1.0)));
            panel.insert(Self::panel(Tone::Surface, Tone::Border));
            {
                let mut head = panel.child().layout(flex::row().gap(Self::cols(2.0)));
                head.child().insert(Self::text(title, Tone::Text, true));
                let mut right = head
                    .child()
                    .item(flex::item().width(Sizing::grow()))
                    .clip(BoundsClip)
                    .layout(flex::row().justify(Justify::End).overflow(true));
                right.child().insert(Self::text(note, Tone::Dim, false));
            }
            // clipped inside the padding, so overflowing content stops short of the border
            panel
                .child()
                .item(flex::item().height(Sizing::grow()))
                .clip(BoundsClip)
                .build(content);
        }
    }

    fn fill(tone: Tone) -> impl Widget<Self, state::Insert> {
        let base = tone.rgb();
        let (stops, border) = match tone {
            Tone::Bar => (
                [mix(base, LIGHT, 0.3), mix(base, DARK, 0.3)],
                Some([mix(base, LIGHT, 0.6), mix(base, DARK, 0.3)]),
            ),
            Tone::BarDim => ([mix(base, Tone::Bar.rgb(), 0.3), mix(base, DARK, 0.35)], None),
            _ => ([base; 2], None),
        };
        Shade {
            stops,
            angle: 90.0,
            border,
            radius: 1.0,
        }
    }

    fn text(text: &str, tone: Tone, bold: bool) -> impl Widget<Self, state::Insert> + '_ {
        let weight = if bold { 700 } else { 400 };
        // one glyph per cell at a 0.6em advance
        Text::new(text).style(TextStyle::new().size(Self::COL / 0.6).weight(weight).color(color(tone.rgb())))
    }

    fn clip() -> impl Clip<Self> {
        BoundsClip
    }
}

const ACCENT: [u8; 3] = Tone::Accent.rgb();
const LIGHT: [u8; 3] = [255, 240, 214];
const DARK: [u8; 3] = [0, 0, 0];

/// two stops on purpose, a third puts the software renderer on a path that is several times slower
struct Shade {
    stops: [[u8; 3]; 2],
    angle: f32,
    border: Option<[[u8; 3]; 2]>,
    radius: f32,
}

impl<G> Widget<DesktopContext<G>, state::Insert> for Shade
where
    G: GraphicsBackend + Paint<FrameRectangle>,
{
    type Response = ();

    fn build(self, mut ui: blit::Ui<'_, DesktopContext<G>, state::Insert>) {
        // the rectangle copies the stops into the frame, so they can live on the stack
        let [first, last] = self.stops;
        let stops = [GradientStop::new(0.0, color(first)), GradientStop::new(1.0, color(last))];
        let mut rectangle = Rectangle::new().radius(BorderRadius::uniform(self.radius));
        rectangle = if first == last {
            rectangle.background(color(first))
        } else {
            rectangle.background(LinearGradient::new(&stops).angle(self.angle))
        };
        let rim;
        if let Some([top, bottom]) = self.border {
            rim = [GradientStop::new(0.0, color(top)), GradientStop::new(1.0, color(bottom))];
            rectangle = rectangle.border(Border::gradient(1.0, LinearGradient::new(&rim).angle(90.0)));
        }
        ui.insert(rectangle);
    }
}

fn color([r, g, b]: [u8; 3]) -> Color {
    Color::rgb(r, g, b)
}

fn mix(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    [0, 1, 2].map(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8)
}

/// loads every font in `BLIT_DEMO_FONTS`, which the flake points at mononoki
pub fn text_system() -> TextSystem {
    let directory = std::env::var_os("BLIT_DEMO_FONTS").expect("BLIT_DEMO_FONTS is unset, run inside `nix develop`");
    let fonts = std::fs::read_dir(directory)
        .expect("BLIT_DEMO_FONTS is not a directory")
        .filter_map(|entry| std::fs::read(entry.ok()?.path()).ok())
        .map(|data| FontData::Shared(data.into()))
        .collect::<Vec<_>>();
    TextSystem::new(
        TextConfig {
            fonts: vec![FontStack {
                id: FontId::default(),
                families: vec![Family::embedded(fonts)],
            }],
            text_cache_capacity: 1024 * 1024,
            layout_cache_capacity: 2 * 1024 * 1024,
        },
        blit_text_parley::Backend::new(),
    )
    .unwrap()
}

/// the desktop's software renderer drawing into memory instead of a window
pub struct Headless {
    renderer: Renderer<VecBuffer<Xrgb8888>, Scanline>,
}

impl Headless {
    pub fn new(width: usize, height: usize, scale: f32) -> Self {
        let mut renderer = Renderer::new(VecBuffer::new(width, height), text_system(), Default::default())
            .strategy(Scanline::default());
        renderer.set_scale(scale);
        Self { renderer }
    }

    pub fn invalidate(&mut self) {
        self.renderer.invalidate_all();
    }
}

impl GraphicsBackend for Headless {
    fn create_image(&mut self, data: ImageData) -> Result<ImageHandle, GraphicsError> {
        Ok(self.renderer.create_image(data))
    }

    fn resume(&mut self, _: Arc<winit::window::Window>) -> Result<(), GraphicsError> {
        Ok(())
    }

    fn suspend(&mut self) {}

    fn resize(&mut self, _: winit::dpi::PhysicalSize<u32>) -> Result<(), GraphicsError> {
        Ok(())
    }

    fn set_scale(&mut self, scale: f32) {
        self.renderer.set_scale(scale);
    }

    fn reset_frame(&mut self) {
        self.renderer.reset_frame();
    }

    fn render(&mut self) -> Result<bool, GraphicsError> {
        // the buffer still holds the previous frame
        self.renderer.render(1);
        Ok(true)
    }
}

impl blit::Context for Headless {
    type Scalar = f32;
}

impl blit::HasFrameStore for Headless {
    fn store(&self) -> &blit::FrameStore {
        self.renderer.store()
    }

    fn store_mut(&mut self) -> &mut blit::FrameStore {
        self.renderer.store_mut()
    }
}

impl<T> Paint<T> for Headless
where
    Renderer<VecBuffer<Xrgb8888>, Scanline>: Paint<T>,
{
    fn paint(&mut self, bounds: LogicalRect, command: &T) {
        self.renderer.paint(bounds, command);
    }
}

impl blit_gui::Context for Headless {
    fn text(&mut self) -> &mut TextSystem {
        self.renderer.text()
    }

    fn push_clip(&mut self, area: LogicalRect, radius: BorderRadius) {
        self.renderer.push_clip(area, radius);
    }

    fn pop_clip(&mut self) {
        self.renderer.pop_clip();
    }
}
