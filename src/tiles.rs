//! tiles, twelve blocks easing between layouts
//!
//! every tile is keyed by its id, so a layout change moves the same nodes instead of rebuilding them, and
//! each one eases from where it was last frame
//!
//! every resting layout leaves an even number of cells around itself, so terminal centering never rounds and
//! both platforms come to rest on the same cells

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use blit::{Easing, Motion, Scalar, Sides, Tween, Ui, Widget};
use blit_layout::{Align, Justify, flex, grid, wrap};

use crate::{Platform, Tone};

const SCENE: f32 = 2.0;

/// odd labels lead with a space so they center on whole cells
const SCENES: [&str; 6] = [
    " flex::row()",
    "grid::new(4)",
    " grid::new(4) with spans",
    "flex::row().align(End)",
    " sort_by_key(height)",
    "wrap::horizontal()",
];

const TONES: [Tone; 6] = [Tone::Accent, Tone::Blue, Tone::Purple, Tone::Cyan, Tone::Pink, Tone::Yellow];

/// bar heights in lines, odd so labels center
const HEIGHTS: [f32; 12] = [9.0, 21.0, 5.0, 15.0, 25.0, 11.0, 3.0, 19.0, 23.0, 7.0, 17.0, 13.0];

/// the shuffled bar order
const SHUFFLED: [usize; 12] = [7, 2, 10, 0, 5, 11, 3, 8, 1, 6, 9, 4];

/// row and column spans for the bento grid
const SPANS: [(u32, u32); 12] = [
    (2, 2),
    (1, 1),
    (1, 1),
    (1, 2),
    (1, 1),
    (1, 1),
    (1, 1),
    (1, 1),
    (1, 1),
    (1, 1),
    (1, 1),
    (1, 1),
];

pub struct Tiles {
    /// shared through BLIT_DEMO_AUTOPLAY like the dashboard's script
    start: SystemTime,
}

impl Default for Tiles {
    fn default() -> Self {
        let start = std::env::var("BLIT_DEMO_AUTOPLAY")
            .ok()
            .and_then(|start| start.parse().ok())
            .map_or(SystemTime::now(), |seconds| UNIX_EPOCH + Duration::from_secs_f64(seconds));
        Self { start }
    }
}

impl<P: Platform> Widget<P> for &mut Tiles {
    type Response = ();

    fn build(self, mut ui: Ui<'_, P>) {
        let scene = match self.start.duration_since(SystemTime::now()) {
            Ok(wait) => {
                ui.timer(wait);
                0
            }
            Err(late) => {
                ui.interval(Duration::from_millis(8));
                (late.duration().as_secs_f32() / SCENE) as usize % SCENES.len()
            }
        };
        let tween = Tween::new(Duration::from_millis(800), Easing::Bezier([0.65, 0.0, 0.35, 1.0]));

        let mut root = ui.layout(flex::column().justify(Justify::Center).align(Align::Center).gap(P::rows(2.0)));
        root.insert(P::fill(Tone::Background));
        root.child()
            .item(flex::item().fixed(P::cols(72.0), P::rows(1.0)))
            .layout(flex::row().justify(Justify::Center).align(Align::Center))
            .child()
            .insert(P::text(SCENES[scene], Tone::Muted, true));

        let stage = root
            .child()
            .item(flex::item().fixed(P::cols(72.0), P::rows(25.0)));
        let scope = stage.scope();
        let mut order = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
        match scene {
            3 => order = SHUFFLED,
            4 => order.sort_by(|&a, &b| HEIGHTS[a].total_cmp(&HEIGHTS[b])),
            _ => {}
        }
        let motion = Motion::new(tween).layout();
        match scene {
            0 => {
                let mut row = stage.layout(flex::row().gap(P::cols(2.0)).justify(Justify::Center).align(Align::Center));
                for id in order {
                    let item = flex::item().fixed(P::cols(4.0), P::rows(3.0));
                    row.child_in(scope, id).item(item).motion(motion).build(block(id));
                }
            }
            1 | 2 => {
                let pad = if scene == 2 { 1.0 } else { 4.0 };
                let mut cells = stage
                    .layout(grid::new(4).column_gap(P::cols(2.0)).row_gap(P::rows(1.0)))
                    .pad(Sides::xy(P::cols(1.0), P::rows(pad)));
                for id in order {
                    let (rows, columns) = if scene == 2 { SPANS[id] } else { (1, 1) };
                    let item = grid::item().height(P::rows(5.0)).row_span(rows).column_span(columns);
                    cells.child_in(scope, id).item(item).motion(motion).build(block(id));
                }
            }
            3 | 4 => {
                let mut bars = stage.layout(flex::row().gap(P::cols(2.0)).justify(Justify::Center).align(Align::End));
                for id in order {
                    let item = flex::item().fixed(P::cols(4.0), P::rows(HEIGHTS[id]));
                    bars.child_in(scope, id).item(item).motion(motion).build(block(id));
                }
            }
            _ => {
                let mut flow = stage
                    .layout(wrap::horizontal().item_gap(P::cols(2.0)).run_gap(P::rows(1.0)).justify(Justify::Center))
                    .pad(Sides::xy(P::Scalar::ZERO, P::rows(1.0)));
                for id in order {
                    let item = wrap::item().fixed(P::cols([8.0, 16.0, 24.0][id % 3]), P::rows(5.0));
                    flow.child_in(scope, id).item(item).motion(motion).build(block(id));
                }
            }
        }
    }
}

fn block<P: Platform>(id: usize) -> impl Widget<P> {
    move |ui: Ui<'_, P>| {
        let mut block = ui
            .layout(flex::row().justify(Justify::Center).align(Align::Center))
            .pad(Sides::xy(P::cols(0.5), P::rows(0.0)));
        block.insert(P::fill(TONES[id % TONES.len()]));
        let label = ["01", "02", "03", "04", "05", "06", "07", "08", "09", "10", "11", "12"][id];
        block.child().insert(P::text(label, Tone::Background, true));
    }
}
