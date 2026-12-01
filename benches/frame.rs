//! frame timings for the dashboard, the terminal at 230×70 and the software renderer at 5K
//!
//! - `build_layout` rebuilds and lays out an unchanged dashboard
//! - `idle` is a whole frame where nothing changed, so almost nothing is drawn
//! - `repaint` draws every cell or pixel again
//! - `animate` switches the chart range and steps through the springs, per frame

use std::time::{Duration, Instant};

use blit::{FrameInfo, Size, Tree, input::Input};
use blit_demo::{Dashboard, Range, gui::Headless};
use blit_desktop::{DesktopContext, GraphicsBackend};
use blit_tui::{RendererConfig, TuiContext};
use divan::{Bencher, counter::ItemsCount};

fn main() {
    divan::main()
}

const FRAME: Duration = Duration::from_millis(16);
const ANIMATION_FRAMES: usize = 30;

mod tui {
    use super::*;

    struct Session {
        tree: Tree<TuiContext>,
        context: TuiContext,
        dashboard: Dashboard<i32>,
        time: Duration,
    }

    impl Session {
        fn new() -> Self {
            let mut context = TuiContext::default();
            context.renderer.resize(RendererConfig::new().columns(230).rows(70));
            let mut session = Self {
                tree: Tree::default(),
                context,
                dashboard: Dashboard::default(),
                time: Duration::ZERO,
            };
            // settles the first layout and any motion it starts
            for _ in 0..60 {
                session.step();
            }
            session
        }

        fn build_layout(&mut self) {
            self.time += FRAME;
            self.context.store.clear();
            let dashboard = &mut self.dashboard;
            self.tree.build(
                &mut self.context,
                FrameInfo::new(Size::new(230, 70)),
                self.time,
                Input::None,
                |ui: blit::Ui<'_, TuiContext>| ui.build(dashboard),
            );
            self.tree.layout(&mut self.context);
        }

        fn paint(&mut self) {
            self.context.renderer.begin_frame();
            self.tree.paint(
                &mut self.context,
                |cx, area, _| cx.renderer.push_clip(area),
                |cx| cx.renderer.pop_clip(),
            );
            self.context.store.clear();
            self.context.renderer.end_frame();
        }

        fn step(&mut self) {
            self.build_layout();
            self.paint();
        }
    }

    #[divan::bench]
    fn build_layout(bencher: Bencher) {
        let mut session = Session::new();
        bencher.bench_local(|| session.build_layout());
    }

    #[divan::bench]
    fn idle(bencher: Bencher) {
        let mut session = Session::new();
        bencher.bench_local(|| session.step());
    }

    #[divan::bench]
    fn repaint(bencher: Bencher) {
        bencher
            .with_inputs(|| {
                let mut session = Session::new();
                // a resize invalidates every cell
                session
                    .context
                    .renderer
                    .resize(RendererConfig::new().columns(1).rows(1));
                session
                    .context
                    .renderer
                    .resize(RendererConfig::new().columns(230).rows(70));
                session
            })
            .bench_local_refs(|session| session.step());
    }

    #[divan::bench]
    fn animate(bencher: Bencher) {
        let mut session = Session::new();
        bencher.counter(ItemsCount::new(ANIMATION_FRAMES)).bench_local(|| {
            session.dashboard.range = if session.dashboard.range == Range::Week {
                Range::Month
            } else {
                Range::Week
            };
            for _ in 0..ANIMATION_FRAMES {
                session.step();
            }
        });
    }
}

mod gui {
    use super::*;

    const LOGICAL: Size<f32> = Size::new(2560.0, 1440.0);

    struct Session {
        tree: Tree<DesktopContext<Headless>>,
        context: DesktopContext<Headless>,
        dashboard: Dashboard<f32>,
        time: Duration,
    }

    impl Session {
        fn new() -> Self {
            let mut session = Self {
                tree: Tree::default(),
                context: DesktopContext::new(Headless::new(5120, 2880, 2.0)),
                dashboard: Dashboard::default(),
                time: Duration::ZERO,
            };
            for _ in 0..60 {
                session.step();
            }
            session
        }

        fn build_layout(&mut self) {
            self.time += FRAME;
            let dashboard = &mut self.dashboard;
            self.context.graphics.reset_frame();
            self.tree.build(
                &mut self.context,
                FrameInfo::new(LOGICAL),
                self.time,
                Input::None,
                |ui: blit::Ui<'_, DesktopContext<Headless>>| ui.build(dashboard),
            );
            self.tree.layout(&mut self.context);
        }

        fn paint(&mut self) {
            self.tree.paint(
                &mut self.context,
                |cx, area, radius| cx.graphics.push_clip(area, radius),
                |cx| cx.graphics.pop_clip(),
            );
            self.context
                .graphics
                .render(&mut self.context.profiler, Instant::now())
                .unwrap();
        }

        fn step(&mut self) {
            self.build_layout();
            self.paint();
        }
    }

    #[divan::bench]
    fn build_layout(bencher: Bencher) {
        let mut session = Session::new();
        bencher.bench_local(|| session.build_layout());
    }

    #[divan::bench]
    fn idle(bencher: Bencher) {
        let mut session = Session::new();
        bencher.bench_local(|| session.step());
    }

    #[divan::bench]
    fn repaint(bencher: Bencher) {
        let mut session = Session::new();
        bencher.bench_local(|| {
            session.build_layout();
            session.context.graphics.invalidate();
            session.paint();
        });
    }

    #[divan::bench]
    fn animate(bencher: Bencher) {
        let mut session = Session::new();
        bencher.counter(ItemsCount::new(ANIMATION_FRAMES)).bench_local(|| {
            session.dashboard.range = if session.dashboard.range == Range::Week {
                Range::Month
            } else {
                Range::Week
            };
            for _ in 0..ANIMATION_FRAMES {
                session.step();
            }
        });
    }
}
