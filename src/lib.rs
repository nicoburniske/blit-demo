//! cursus, one dashboard for the terminal and the desktop
//!
//! the dashboard is written once against [`Platform`]. a platform only says how big a
//! character and a control are, and how to draw a panel, a fill, and some text

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use blit::{Clip, Constraints, KeyboardEvent, Motion, Point, Rect, Scalar, Sides, Size, Spring, Target, Ui, Widget, state};
use blit_layout::{Align, Justify, Sizing, absolute, flex};
use blit_widgets::interact;

pub mod gui;
pub mod tiles;
pub mod tui;

/// everything that differs between the terminal and the desktop
pub trait Platform: blit_widgets::Context + Sized {
    /// width of one character
    const COL: Self::Scalar;
    /// height of one line
    const ROW: Self::Scalar;
    /// height of anything you can click
    const CONTROL: Self::Scalar;

    fn panel(background: Tone, border: Tone) -> impl Widget<Self, state::Insert>;

    /// a panel around `content`, titled with `title` and `note`
    fn section<'a>(title: &'a str, note: &'a str, content: impl Widget<Self> + 'a) -> impl Widget<Self> + 'a;

    fn fill(tone: Tone) -> impl Widget<Self, state::Insert>;

    fn text(text: &str, tone: Tone, bold: bool) -> impl Widget<Self, state::Insert> + '_;

    fn clip() -> impl Clip<Self>;

    /// fractions below half a character vanish in the terminal
    fn cols(n: f32) -> Self::Scalar {
        Self::Scalar::from_f32(n * Self::COL.to_f32())
    }

    fn rows(n: f32) -> Self::Scalar {
        Self::Scalar::from_f32(n * Self::ROW.to_f32())
    }
}

pub struct Dashboard {
    pub page: Page,
    pub range: Range,
    pub collapsed: bool,
    /// deploy ids in each pipeline column
    pub pipeline: [(&'static str, Vec<usize>); 3],
    next_deploy: usize,
    /// plays [`SCRIPT`] for recording. BLIT_DEMO_AUTOPLAY may hold a unix time in seconds so separate processes
    /// start the script together
    autoplay: Option<SystemTime>,
    /// seconds into the loop at the last frame
    clock: f32,
    /// the card being dragged by the script and where its pointer started
    drag: Option<(Drag, f32, Option<(f32, f32)>)>,
}

#[derive(Clone, Copy)]
enum Step {
    Range(Range),
    Page(Page),
    Collapse(bool),
    Move(usize, usize, usize),
    Deploy,
    Reset,
}

/// a card carried from one column into another between two times
#[derive(Clone, Copy)]
struct Drag {
    start: f32,
    end: f32,
    id: usize,
    to: usize,
}

const LOOP: f32 = 12.6;

const SCRIPT: [(f32, Step); 14] = [
    (0.8, Step::Range(Range::Quarter)),
    (1.9, Step::Range(Range::Week)),
    (3.0, Step::Range(Range::Month)),
    (3.8, Step::Page(Page::Pipeline)),
    (6.4, Step::Move(0, 1, 0)),
    (6.55, Step::Move(3, 2, 0)),
    (6.7, Step::Move(5, 0, 0)),
    (7.6, Step::Deploy),
    (8.4, Step::Collapse(true)),
    (10.8, Step::Collapse(false)),
    (11.6, Step::Page(Page::Overview)),
    (11.6, Step::Reset),
    (11.6, Step::Range(Range::Month)),
    (11.6, Step::Collapse(false)),
];

const DRAGS: [Drag; 2] = [
    Drag { start: 4.6, end: 5.8, id: 2, to: 2 },
    Drag { start: 9.0, end: 10.0, id: 9, to: 1 },
];

impl Default for Dashboard {
    fn default() -> Self {
        let autoplay = std::env::var("BLIT_DEMO_AUTOPLAY").ok().map(|start| {
            start
                .parse()
                .map_or(SystemTime::now(), |seconds| UNIX_EPOCH + Duration::from_secs_f64(seconds))
        });
        Self {
            autoplay,
            clock: 0.0,
            drag: None,
            page: Page::Overview,
            range: Range::Month,
            collapsed: false,
            pipeline: [
                ("QUEUED", vec![0, 1, 2]),
                ("RUNNING", vec![3, 4]),
                ("SHIPPED", vec![5, 6, 7, 8]),
            ],
            next_deploy: 9,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Overview,
    Pipeline,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Range {
    Week,
    Month,
    Quarter,
}

impl Range {
    const ALL: [Self; 3] = [Self::Week, Self::Month, Self::Quarter];

    fn index(self) -> usize {
        self as usize
    }
}

impl<P: Platform> Widget<P> for &mut Dashboard {
    type Response = ();

    fn build(self, mut ui: Ui<'_, P>) {
        let spring = Spring::new(Duration::from_millis(350), 0.2);
        let toggle = ui.interact(interact::keyboard(|event| match event {
            KeyboardEvent::Text('s') => Some(()),
            _ => None,
        }));
        if toggle.is_some() {
            self.collapsed = !self.collapsed;
        }
        // the script is a function of wall clock time since the shared start, so every platform plays the same
        // frames. the last steps restore the first frame so the clip loops
        if let Some(start) = self.autoplay {
            match start.duration_since(SystemTime::now()) {
                Ok(wait) => {
                    ui.timer(wait);
                }
                Err(late) => {
                    // keeps frames coming while the script plays
                    ui.interval(Duration::from_millis(8));
                    let now = late.duration().as_secs_f32() % LOOP;
                    if now < self.clock {
                        self.clock = 0.0;
                    }
                    for &(_, step) in SCRIPT.iter().filter(|(at, _)| (self.clock..now).contains(at)) {
                        match step {
                            Step::Range(range) => self.range = range,
                            Step::Page(page) => self.page = page,
                            Step::Collapse(collapsed) => self.collapsed = collapsed,
                            Step::Move(id, column, row) => {
                                for (_, cards) in self.pipeline.iter_mut() {
                                    cards.retain(|&other| other != id);
                                }
                                self.pipeline[column].1.insert(row, id);
                            }
                            Step::Deploy => {
                                self.pipeline[0].1.push(self.next_deploy);
                                self.next_deploy += 1;
                            }
                            Step::Reset => {
                                let fresh = Dashboard::default();
                                self.pipeline = fresh.pipeline;
                                self.next_deploy = fresh.next_deploy;
                            }
                        }
                    }
                    self.clock = now;
                    let drag = DRAGS.iter().find(|drag| (drag.start..drag.end).contains(&now));
                    self.drag = drag.map(|&drag| {
                        let origin = self.drag.and_then(|(_, _, origin)| origin);
                        (drag, (now - drag.start) / (drag.end - drag.start), origin)
                    });
                }
            }
        }

        let mut root = ui.layout(flex::row().align(Align::Stretch));
        root.insert(P::fill(Tone::Background));

        let collapsed = self.collapsed;
        let width = if collapsed { P::cols(7.0) } else { P::cols(24.0) };
        // a child is finished when its ui drops, so each one lives in its own block
        {
            let mut sidebar = root
                .child()
                .item(flex::item().width(Sizing::fixed(width)))
                .motion(Motion::new(spring).width())
                .clip(P::clip())
                .layout(flex::row().overflow(true).align(Align::Stretch));
            sidebar.insert(P::fill(Tone::Sidebar));
            // collapsed content follows the springing width so its icons stay centered
            let nav_width = if collapsed {
                Sizing::grow()
            } else {
                Sizing::fixed(P::cols(24.0))
            };
            let mut nav = sidebar
                .child()
                .item(flex::item().width(nav_width))
                .layout(flex::column().gap(P::rows(0.3)).align(Align::Stretch))
                .pad(Sides::xy(P::cols(1.0), P::rows(1.0)));
            // every row is one fixed height in both states, so nothing moves vertically when the sidebar toggles
            let row_height = P::CONTROL;
            let row = |selected: bool, hovered: bool, icon: &'static str, label: &'static str| {
                move |ui: Ui<'_, P>| {
                    let justify = if collapsed { Justify::Center } else { Justify::Start };
                    let mut row = ui.layout(flex::row().align(Align::Center).justify(justify));
                    if selected || hovered {
                        row.insert(P::fill(Tone::Raised));
                    }
                    let tone = if selected { Tone::Accent } else { Tone::Muted };
                    if collapsed {
                        row.child().insert(P::text(icon, tone, true));
                        return;
                    }
                    {
                        let mut marker = row.child().item(
                            flex::item()
                                .width(Sizing::fixed(P::cols(0.5)))
                                .height(Sizing::fixed(row_height)),
                        );
                        if selected {
                            marker.insert(P::fill(Tone::Accent));
                        }
                    }
                    row.child()
                        .item(flex::item().width(Sizing::fixed(P::cols(1.5))))
                        .insert(());
                    row.child()
                        .item(flex::item().width(Sizing::fixed(P::cols(2.5))))
                        .insert(P::text(icon, tone, true));
                    let tone = if selected { Tone::Text } else { Tone::Muted };
                    row.child().insert(P::text(label, tone, selected));
                }
            };
            // a letter on a tile rather than a symbol, terminal fonts draw symbols at odd widths
            let mark = |text: &'static str| {
                move |ui: Ui<'_, P>| {
                    let mut tile = ui.layout(flex::row().align(Align::Center).justify(Justify::Center));
                    tile.insert(P::fill(Tone::Accent));
                    tile.child().insert(P::text(text, Tone::Background, true));
                }
            };
            let tile = flex::item()
                .width(Sizing::fixed(P::cols(3.0)))
                .height(Sizing::fixed(P::rows(1.0)));
            {
                let mut logo = nav.child().item(flex::item().height(Sizing::fixed(row_height)));
                let press = logo.interact(interact::press());
                if press.clicked {
                    self.collapsed = !self.collapsed;
                }
                let justify = if collapsed { Justify::Center } else { Justify::Start };
                let mut logo = logo.layout(flex::row().align(Align::Center).justify(justify));
                if press.hovered {
                    logo.insert(P::fill(Tone::Raised));
                }
                if collapsed {
                    logo.child()
                        .item(tile)
                        .build(mark(if press.hovered { "»" } else { "C" }));
                } else {
                    logo.child()
                        .item(flex::item().width(Sizing::fixed(P::cols(0.5) + P::cols(0.5))))
                        .insert(());
                    logo.child().item(tile).build(mark("C"));
                    logo.child()
                        .item(flex::item().width(Sizing::fixed(P::cols(0.5))))
                        .insert(());
                    logo.child().item(flex::item().width(Sizing::grow())).insert(P::text(
                        "cursus",
                        Tone::Text,
                        true,
                    ));
                    let tone = if press.hovered { Tone::Text } else { Tone::Dim };
                    logo.child().insert(P::text("«", tone, true));
                    logo.child()
                        .item(flex::item().width(Sizing::fixed(P::cols(1.5))))
                        .insert(());
                }
            }
            nav.child()
                .item(flex::item().height(Sizing::fixed(P::rows(1.0))))
                .insert(());
            for (index, (icon, label, page)) in PAGES.into_iter().enumerate() {
                let mut item = nav.child_id(index).item(flex::item().height(Sizing::fixed(row_height)));
                let press = item.interact(interact::press());
                if press.clicked {
                    self.page = page;
                }
                item.build(row(self.page == page, press.hovered, icon, label));
            }
        }

        let mut main = root
            .child()
            .item(flex::item().width(Sizing::grow()))
            .clip(P::clip())
            .layout(flex::column().gap(P::rows(1.0)).align(Align::Stretch))
            .pad(Sides::xy(P::cols(2.0), P::rows(1.0)));

        {
            // the title and search share what the buttons leave, so a narrow or zoomed window clips them
            let mut header = main.child().layout(flex::row().gap(P::cols(2.0)).align(Align::Center));
            {
                let mut title = header
                    .child()
                    .item(flex::item().width(Sizing::grow()))
                    .clip(P::clip())
                    .layout(flex::column());
                let heading = match self.page {
                    Page::Overview => "OVERVIEW",
                    Page::Pipeline => "PIPELINE",
                };
                title.child().insert(P::text(heading, Tone::Text, true));
                title
                    .child()
                    .insert(P::text(SUBTITLES[self.range.index()], Tone::Muted, false));
            }
            {
                let mut search = header
                    .child()
                    .item(
                        flex::item()
                            .width(Sizing::grow_range(P::Scalar::ZERO, P::cols(36.0)))
                            .height(Sizing::fixed(P::CONTROL)),
                    )
                    .clip(P::clip())
                    .layout(flex::row().align(Align::Center).gap(P::cols(1.0)))
                    .pad(Sides::xy(P::cols(2.0), P::Scalar::ZERO));
                search.insert(P::fill(Tone::Surface));
                search
                    .child()
                    .item(flex::item().width(Sizing::grow()))
                    .clip(P::clip())
                    .insert(P::text("grep services, deploys", Tone::Dim, false));
                search.child().insert(P::text("/", Tone::Dim, false));
            }
            {
                let mut ranges = header.child().layout(flex::row().gap(P::cols(1.0)));
                for range in Range::ALL {
                    let kind = if range == self.range {
                        Kind::Selected
                    } else {
                        Kind::Normal
                    };
                    if ranges.child().build(Button::new(RANGES[range.index()], kind)) {
                        self.range = range;
                    }
                }
            }
            header.child().build(Button::new("EXPORT", Kind::Normal));
            if header.child().build(Button::new("DEPLOY", Kind::Primary)) {
                self.pipeline[0].1.push(self.next_deploy);
                self.next_deploy += 1;
                self.page = Page::Pipeline;
            }
        }

        match self.page {
            Page::Overview => {
                let range = self.range.index();
                {
                    let mut cards = main.child().layout(flex::row().gap(P::cols(2.0)));
                    for stat in STATS.iter() {
                        let mut card = cards
                            .child()
                            .item(flex::item().width(Sizing::grow()))
                            .layout(flex::column().gap(P::rows(0.3)).align(Align::Stretch))
                            .pad(Sides::xy(P::cols(2.0), P::rows(0.6)));
                        card.insert(P::panel(Tone::Surface, Tone::Accent));
                        card.child().insert(P::text(stat.label, Tone::Muted, false));
                        {
                            let mut value = card.child().layout(flex::row().gap(P::cols(1.0)));
                            value.child().insert(P::text(stat.values[range], Tone::Text, true));
                            let delta = if stat.good[range] { Tone::Good } else { Tone::Bad };
                            value.child().build(badge(stat.deltas[range], delta));
                        }
                        let mut bars = card
                            .child()
                            .item(flex::item().height(Sizing::fixed(P::rows(3.0))))
                            .layout(flex::row().gap(P::cols(1.0)).align(Align::End));
                        let shift = range * 3;
                        for bar in 0..stat.bars.len() {
                            let value = stat.bars[(bar + shift) % stat.bars.len()];
                            let tone = if bar == stat.bars.len() - 1 {
                                Tone::Accent
                            } else {
                                Tone::BarDim
                            };
                            bars.child_id(bar)
                                .item(flex::item().width(Sizing::grow()).height(Sizing::percent(value)))
                                .motion(Motion::new(spring).height())
                                .insert(P::fill(tone));
                        }
                    }
                }

                {
                    let mut middle = main
                        .child()
                        .item(flex::item().height(Sizing::grow()).weight(1.2))
                        .layout(flex::row().gap(P::cols(2.0)).align(Align::Stretch));
                    middle
                        .child()
                        .item(flex::item().width(Sizing::grow()).weight(2.6))
                        .build(P::section(
                            "REQUESTS PER DAY",
                            "millions · all provinces",
                            |ui: Ui<'_, P>| {
                                let mut chart = ui.layout(flex::row().gap(P::cols(1.0)).align(Align::Stretch));
                                {
                                    let mut axis = chart
                                        .child()
                                        .item(flex::item().width(Sizing::fixed(P::cols(3.0))))
                                        .layout(flex::column().justify(Justify::SpaceBetween));
                                    for label in ["40", "30", "20", "10", "0"] {
                                        axis.child().insert(P::text(label, Tone::Dim, false));
                                    }
                                }
                                let mut plot = chart
                                    .child()
                                    .item(flex::item().width(Sizing::grow()))
                                    .layout(flex::column().gap(P::rows(0.3)).align(Align::Stretch));
                                // bars keep their day as their id, so changing the range moves them instead of rebuilding them
                                let days = DAYS[range];
                                {
                                    let mut bars = plot
                                        .child()
                                        .item(flex::item().height(Sizing::grow()))
                                        .layout(flex::row().gap(P::cols(GAPS[range])).align(Align::End));
                                    let first = REQUESTS.len() - days;
                                    for (day, &value) in REQUESTS.iter().enumerate().skip(first) {
                                        let tone = if day == REQUESTS.len() - 1 {
                                            Tone::Accent
                                        } else if value < 20.0 {
                                            Tone::BarDim
                                        } else {
                                            Tone::Bar
                                        };
                                        bars.child_id(day)
                                            .item(
                                                flex::item()
                                                    .width(Sizing::grow())
                                                    .height(Sizing::percent(value / 40.0)),
                                            )
                                            .motion(Motion::new(spring).layout())
                                            .insert(P::fill(tone));
                                    }
                                }
                                let mut ticks = plot.child().layout(flex::row().justify(Justify::SpaceBetween));
                                for tick in TICKS[range] {
                                    ticks.child().insert(P::text(tick, Tone::Dim, false));
                                }
                            },
                        ));
                    middle
                        .child()
                        .item(flex::item().width(Sizing::grow()))
                        .build(P::section("TRAFFIC BY PROVINCE", "share", |ui: Ui<'_, P>| {
                            let mut list =
                                ui.layout(flex::column().overflow(true).gap(P::rows(0.6)).align(Align::Stretch));
                            for (index, (name, tone)) in REGIONS.iter().enumerate() {
                                let (share, label) = SHARES[range][index];
                                let mut region = list
                                    .child_id(index)
                                    .layout(flex::column().gap(P::rows(0.2)).align(Align::Stretch));
                                {
                                    let mut line = region.child().layout(flex::row());
                                    line.child().item(flex::item().width(Sizing::grow())).insert(P::text(
                                        name,
                                        Tone::Text,
                                        false,
                                    ));
                                    line.child().insert(P::text(label, Tone::Muted, false));
                                }
                                let mut track = region
                                    .child()
                                    .item(flex::item().height(Sizing::fixed(P::rows(0.5))))
                                    .layout(flex::row().align(Align::Stretch));
                                track.insert(P::fill(Tone::Track));
                                track
                                    .child()
                                    .item(flex::item().width(Sizing::percent(share * 2.0)))
                                    .motion(Motion::new(spring).width())
                                    .insert(P::fill(*tone));
                            }
                        }));
                }

                let mut bottom = main
                    .child()
                    .item(flex::item().height(Sizing::grow()).weight(1.4))
                    .layout(flex::row().gap(P::cols(2.0)).align(Align::Stretch));
                bottom
                    .child()
                    .item(flex::item().width(Sizing::grow()).weight(2.6))
                    .build(P::section(
                        "RECENT DEPLOYS",
                        "15 in the last hour",
                        |ui: Ui<'_, P>| {
                            let mut table = ui.layout(flex::column().overflow(true).align(Align::Stretch));
                            {
                                let mut head = table
                                    .child()
                                    .layout(flex::row())
                                    .pad(Sides::xy(P::cols(1.0), P::rows(0.0)));
                                head.insert(P::fill(Tone::Raised));
                                for (label, width) in COLUMNS {
                                    head.child()
                                        .item(flex::item().width(Sizing::fixed(P::cols(width))))
                                        .insert(P::text(label, Tone::Dim, false));
                                }
                                head.child().item(flex::item().width(Sizing::grow())).insert(());
                                head.child().insert(P::text("WHEN", Tone::Dim, false));
                            }
                            table
                                .child()
                                .item(flex::item().height(Sizing::fixed(P::rows(0.4))))
                                .insert(());
                            for (index, when) in WHEN.iter().enumerate() {
                                let deploy = &DEPLOYS[index % DEPLOYS.len()];
                                let mut row = table
                                    .child_id(index)
                                    .layout(flex::row().align(Align::Center))
                                    .pad(Sides::xy(P::cols(1.0), P::rows(0.1)));
                                let press = row.interact(interact::press());
                                if press.hovered {
                                    row.insert(P::fill(Tone::Surface));
                                }
                                let cells = [
                                    (deploy.id, Tone::Muted),
                                    (deploy.service, Tone::Text),
                                    (deploy.env, Tone::Muted),
                                ];
                                for (cell, (text, tone)) in cells.into_iter().enumerate() {
                                    row.child()
                                        .item(flex::item().width(Sizing::fixed(P::cols(COLUMNS[cell].1))))
                                        .insert(P::text(text, tone, false));
                                }
                                {
                                    let mut status = row
                                        .child()
                                        .item(flex::item().width(Sizing::fixed(P::cols(COLUMNS[3].1))))
                                        .layout(flex::row());
                                    let tone = deploy.status.tone();
                                    status.child().insert(P::text("● ", tone, false));
                                    status.child().insert(P::text(deploy.status.label(), tone, false));
                                }
                                row.child()
                                    .item(flex::item().width(Sizing::fixed(P::cols(COLUMNS[4].1))))
                                    .insert(P::text(deploy.duration, Tone::Muted, false));
                                {
                                    let author = &AUTHORS[deploy.author];
                                    let mut who = row
                                        .child()
                                        .item(flex::item().width(Sizing::fixed(P::cols(COLUMNS[5].1))))
                                        .layout(flex::row().gap(P::cols(1.0)));
                                    who.child().build(badge(author.initials, author.tone));
                                    who.child().insert(P::text(author.name, Tone::Text, false));
                                }
                                row.child().item(flex::item().width(Sizing::grow())).insert(());
                                row.child().insert(P::text(when, Tone::Dim, false));
                            }
                        },
                    ));
                bottom
                    .child()
                    .item(flex::item().width(Sizing::grow()))
                    .build(P::section("LOG", "live", |ui: Ui<'_, P>| {
                        let mut feed = ui.layout(flex::column().overflow(true).gap(P::rows(0.6)).align(Align::Stretch));
                        for (index, (author, action, when)) in ACTIVITY.iter().enumerate() {
                            let author = &AUTHORS[*author];
                            let mut item = feed.child_id(index).layout(flex::row().gap(P::cols(1.0)));
                            item.child().build(badge(author.initials, author.tone));
                            let mut text = item.child().layout(flex::column());
                            {
                                let mut line = text.child().layout(flex::row().gap(P::cols(1.0)));
                                line.child().insert(P::text(author.name, Tone::Text, true));
                                line.child().insert(P::text(action, Tone::Muted, false));
                            }
                            text.child().insert(P::text(when, Tone::Dim, false));
                        }
                    }));
            }
            Page::Pipeline => {
                let card_height = Sizing::fixed(P::rows(4.0));
                let mut board = main
                    .child()
                    .item(flex::item().height(Sizing::grow()))
                    .layout(flex::row().gap(P::cols(2.0)).align(Align::Stretch));
                // cards are keyed in the board's scope, so they keep their state when they change columns
                let scope = board.scope();
                let mut dragged = None;
                // the scripted drag aims for a column, so the columns are read before any is borrowed
                let columns = [0, 1, 2].map(|index| board.at(self.pipeline[index].0).area());
                let script = self.drag;
                let mut origin = None;
                for (name, cards) in self.pipeline.iter() {
                    let mut column = board
                        .child_id(*name)
                        .item(flex::item().width(Sizing::grow()))
                        .layout(flex::column().gap(P::rows(0.5)).align(Align::Stretch))
                        .pad(Sides::xy(P::cols(2.0), P::rows(1.0)));
                    column.insert(P::panel(Tone::Surface, Tone::Border));
                    column.child().insert(P::text(name, Tone::Muted, true));
                    for &id in cards {
                        let mut node = column.child_in(scope, id);
                        let response = node.interact(interact::drag());
                        if response.active {
                            dragged = Some((id, response.position));
                        }
                        let scripted = script
                            .filter(|(drag, ..)| drag.id == id)
                            .zip(node.area())
                            .and_then(|((drag, progress, start), area)| {
                                let to = columns[drag.to]?;
                                let half = (area.width.to_f32() / 2.0, area.height.to_f32() / 2.0);
                                let start = start.unwrap_or((area.x.to_f32() + half.0, area.y.to_f32() + half.1));
                                origin = Some(start);
                                let eased = progress * progress * (3.0 - 2.0 * progress);
                                let end = (
                                    to.x.to_f32() + to.width.to_f32() / 2.0,
                                    to.y.to_f32() + to.height.to_f32() * 0.55,
                                );
                                let arc = (progress * std::f32::consts::PI).sin() * to.height.to_f32() * 0.12;
                                let x = start.0 + (end.0 - start.0) * eased;
                                let y = start.1 + (end.1 - start.1) * eased - arc;
                                dragged = Some((id, Point::new(P::Scalar::from_f32(x), P::Scalar::from_f32(y))));
                                Some(Rect {
                                    x: P::Scalar::from_f32(x - half.0),
                                    y: P::Scalar::from_f32(y - half.1),
                                    ..area
                                })
                            });
                        // it stays lifted on the release frame and lands from there the next
                        let lifted = scripted.or_else(|| {
                            (response.active || response.released)
                                .then(|| node.area())
                                .flatten()
                                .map(|area| Rect {
                                    x: area.x + response.delta.x,
                                    y: area.y + response.delta.y,
                                    ..area
                                })
                        });
                        let Some(area) = lifted else {
                            node.item(flex::item().height(card_height))
                                .motion(Motion::new(spring).position().lift(Target::ROOT))
                                .build(card(id, false));
                            continue;
                        };
                        node.place(
                            Target::ROOT,
                            absolute::place()
                                .x(area.x)
                                .y(area.y)
                                .width(absolute::Sizing::fixed(area.width))
                                .height(absolute::Sizing::fixed(area.height)),
                        )
                        .parent(Target::ROOT)
                        .z_index(1)
                        // no properties so it follows the pointer exactly and keeps its motion state
                        .motion(Motion::new(spring))
                        .build(card(id, true));
                        // the gap where it lands
                        column
                            .child()
                            .item(flex::item().height(card_height))
                            .insert(P::panel(Tone::Background, Tone::Border));
                    }
                }
                if let Some((_, _, start)) = &mut self.drag {
                    *start = origin;
                }
                // the dragged card moves to the column under the pointer, after the cards above the pointer
                if let Some((id, pointer)) = dragged
                    && let Some(column) = self
                        .pipeline
                        .iter()
                        .position(|(name, _)| board.at(*name).area().is_some_and(|area| area.contains(pointer)))
                {
                    let row = self.pipeline[column]
                        .1
                        .iter()
                        .filter(|&&other| other != id)
                        .filter(|&&other| {
                            board
                                .at(Target::THIS.scoped(other))
                                .area()
                                .is_some_and(|area| area.y.lerp(area.y + area.height, 0.5) < pointer.y)
                        })
                        .count();
                    for (_, cards) in self.pipeline.iter_mut() {
                        cards.retain(|&other| other != id);
                    }
                    self.pipeline[column].1.insert(row, id);
                }
            }
        }
    }
}

fn card<P: Platform>(id: usize, lifted: bool) -> impl Widget<P> {
    move |ui: Ui<'_, P>| {
        let deploy = &DEPLOYS[id % DEPLOYS.len()];
        let author = &AUTHORS[deploy.author];
        let border = if lifted { Tone::Accent } else { Tone::Border };
        let mut card = ui
            .layout(flex::column().justify(Justify::Center).align(Align::Stretch))
            .pad(Sides::xy(P::cols(2.0), P::rows(0.2)));
        card.insert(P::panel(Tone::Raised, border));
        {
            let mut top = card.child().layout(flex::row().gap(P::cols(1.0)));
            top.child()
                .item(flex::item().width(Sizing::grow()))
                .insert(P::text(deploy.service, Tone::Text, true));
            top.child().build(badge(author.initials, author.tone));
        }
        let mut bottom = card.child().layout(flex::row().gap(P::cols(1.0)));
        bottom.child().insert(P::text(deploy.id, Tone::Dim, false));
        bottom.child().insert(P::text(deploy.env, Tone::Muted, false));
    }
}

fn badge<P: Platform>(text: &str, tone: Tone) -> impl Widget<P> + '_ {
    move |ui: Ui<'_, P>| {
        let mut badge = ui.layout(flex::row()).pad(Sides::xy(P::cols(0.6), P::rows(0.0)));
        badge.insert(P::fill(tone));
        badge.child().insert(P::text(text, Tone::Background, true));
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Normal,
    Selected,
    Primary,
}

struct Button<'a> {
    label: &'a str,
    kind: Kind,
}

impl<'a> Button<'a> {
    fn new(label: &'a str, kind: Kind) -> Self {
        Self { label, kind }
    }
}

impl<P: Platform> Widget<P> for Button<'_> {
    type Response = bool;

    fn build(self, mut ui: Ui<'_, P>) -> bool {
        let press = ui.interact(interact::press());
        // fills instead of borders, a bordered panel needs three lines in the terminal
        let (background, text) = match self.kind {
            Kind::Primary => (Tone::Accent, Tone::Background),
            Kind::Selected => (Tone::Raised, Tone::Accent),
            Kind::Normal if press.hovered => (Tone::Raised, Tone::Text),
            Kind::Normal => (Tone::Surface, Tone::Text),
        };
        let mut button = ui
            .constrain(Constraints {
                min: Size::new(P::Scalar::ZERO, P::CONTROL),
                max: Size::new(P::Scalar::UNBOUNDED, P::CONTROL),
            })
            .layout(flex::row().align(Align::Center).justify(Justify::Center))
            .pad(Sides::xy(P::cols(2.0), P::Scalar::ZERO));
        button.insert(P::fill(background));
        button
            .child()
            .insert(P::text(self.label, text, self.kind != Kind::Normal));
        press.clicked
    }
}

/// a color both platforms agree on
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Background,
    Sidebar,
    Surface,
    Raised,
    Border,
    Track,
    Text,
    Muted,
    Dim,
    Accent,
    Bar,
    BarDim,
    Good,
    Warn,
    Bad,
    Blue,
    Purple,
    Cyan,
    Pink,
    Yellow,
}

impl Tone {
    pub const fn rgb(self) -> [u8; 3] {
        match self {
            Self::Background => [10, 9, 12],
            Self::Sidebar => [6, 6, 8],
            Self::Surface => [17, 15, 18],
            Self::Raised => [34, 26, 24],
            Self::Border => [92, 46, 18],
            Self::Track => [34, 26, 24],
            Self::Text => [240, 230, 208],
            Self::Muted => [170, 150, 124],
            Self::Dim => [106, 90, 74],
            Self::Accent => [255, 106, 0],
            Self::Bar => [80, 176, 100],
            Self::BarDim => [36, 82, 50],
            Self::Good => [96, 224, 120],
            Self::Warn => [255, 196, 0],
            Self::Bad => [232, 32, 44],
            Self::Blue => [124, 112, 218],
            Self::Purple => [184, 76, 194],
            Self::Cyan => [112, 164, 178],
            Self::Pink => [254, 119, 119],
            Self::Yellow => [238, 238, 119],
        }
    }
}

//
// data
//

/// icon, label and page for each sidebar row
const PAGES: [(&str, &str, Page); 2] = [("I", "OVERVIEW", Page::Overview), ("II", "PIPELINE", Page::Pipeline)];

const RANGES: [&str; 3] = ["VII", "XXX", "XC"];

const SUBTITLES: [&str; 3] = [
    "all provinces · last 7 days · synced 12s ago",
    "all provinces · last 30 days · synced 12s ago",
    "all provinces · last 90 days · synced 12s ago",
];

const DAYS: [usize; 3] = [7, 30, 90];

/// gaps between chart bars in characters
const GAPS: [f32; 3] = [3.0, 1.0, 0.3];

const TICKS: [&[&str]; 3] = [
    &["mon", "tue", "wed", "thu", "fri", "sat", "sun"],
    &["1", "8", "15", "22", "30"],
    &["1", "30", "60", "90"],
];

/// requests per day in millions
const REQUESTS: [f32; 90] = [
    21.0, 23.1, 28.7, 25.5, 26.2, 15.2, 13.0, 21.6, 28.1, 27.5, 25.2, 23.3, 19.3, 15.6, 27.4, 24.6, 28.1, 23.7, 30.2,
    14.2, 13.2, 23.1, 22.9, 29.5, 28.6, 26.9, 21.0, 17.2, 29.6, 27.6, 29.9, 26.3, 28.9, 21.3, 18.6, 26.2, 30.9, 29.2,
    25.0, 30.4, 20.6, 15.8, 31.1, 30.9, 32.4, 27.2, 29.1, 22.7, 22.9, 30.0, 33.4, 27.4, 29.6, 29.9, 16.8, 17.7, 28.5,
    28.3, 31.1, 28.3, 30.6, 17.7, 18.0, 33.5, 33.8, 32.2, 29.7, 36.3, 22.2, 19.5, 32.8, 33.7, 33.7, 29.0, 31.8, 24.7,
    18.5, 36.0, 30.8, 36.3, 30.1, 35.9, 26.5, 23.9, 32.1, 29.9, 33.6, 38.6, 36.2, 28.1,
];

struct Stat {
    label: &'static str,
    values: [&'static str; 3],
    deltas: [&'static str; 3],
    good: [bool; 3],
    /// mini chart heights from zero to one
    bars: [f32; 14],
}

const STATS: [Stat; 4] = [
    Stat {
        label: "REQUESTS",
        values: ["298M", "1.28B", "3.71B"],
        deltas: ["+4.1%", "+12.4%", "+31.0%"],
        good: [true, true, true],
        bars: [
            0.3, 0.45, 0.4, 0.55, 0.35, 0.6, 0.5, 0.7, 0.55, 0.65, 0.75, 0.6, 0.8, 1.0,
        ],
    },
    Stat {
        label: "ACTIVE USERS",
        values: ["61,204", "84,312", "97,880"],
        deltas: ["+1.2%", "+3.1%", "+9.8%"],
        good: [true, true, true],
        bars: [
            0.55, 0.6, 0.5, 0.65, 0.6, 0.7, 0.55, 0.75, 0.6, 0.7, 0.65, 0.8, 0.7, 0.9,
        ],
    },
    Stat {
        label: "P99 LATENCY",
        values: ["174 ms", "182 ms", "201 ms"],
        deltas: ["-2.3%", "-8.6%", "+4.4%"],
        good: [true, true, false],
        bars: [
            0.9, 0.8, 0.95, 0.7, 0.85, 0.6, 0.75, 0.65, 0.7, 0.55, 0.6, 0.5, 0.45, 0.5,
        ],
    },
    Stat {
        label: "ERROR RATE",
        values: ["0.31%", "0.42%", "0.57%"],
        deltas: ["-0.02%", "+0.08%", "+0.19%"],
        good: [true, false, false],
        bars: [
            0.3, 0.35, 0.45, 0.3, 0.4, 0.55, 0.4, 0.5, 0.6, 0.45, 0.55, 0.7, 0.6, 0.85,
        ],
    },
];

const REGIONS: [(&str, Tone); 6] = [
    ("italia", Tone::Accent),
    ("gallia", Tone::Blue),
    ("hispania", Tone::Purple),
    ("aegyptus", Tone::Cyan),
    ("britannia", Tone::Pink),
    ("syria", Tone::Yellow),
];

/// share of requests per region for each range
const SHARES: [[(f32, &str); 6]; 3] = [
    [
        (0.412, "41.2%"),
        (0.221, "22.1%"),
        (0.163, "16.3%"),
        (0.098, "9.8%"),
        (0.071, "7.1%"),
        (0.035, "3.5%"),
    ],
    [
        (0.382, "38.2%"),
        (0.247, "24.7%"),
        (0.149, "14.9%"),
        (0.113, "11.3%"),
        (0.066, "6.6%"),
        (0.043, "4.3%"),
    ],
    [
        (0.351, "35.1%"),
        (0.268, "26.8%"),
        (0.132, "13.2%"),
        (0.127, "12.7%"),
        (0.071, "7.1%"),
        (0.051, "5.1%"),
    ],
];

const COLUMNS: [(&str, f32); 6] = [
    ("DEPLOY", 11.0),
    ("SERVICE", 19.0),
    ("ENV", 11.0),
    ("STATUS", 12.0),
    ("DURATION", 10.0),
    ("AUTHOR", 18.0),
];

#[derive(Clone, Copy)]
enum Status {
    Success,
    Running,
    Failed,
}

impl Status {
    fn tone(self) -> Tone {
        match self {
            Self::Success => Tone::Good,
            Self::Running => Tone::Warn,
            Self::Failed => Tone::Bad,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Success => "success",
            Self::Running => "running",
            Self::Failed => "failed",
        }
    }
}

struct Deploy {
    id: &'static str,
    service: &'static str,
    env: &'static str,
    status: Status,
    duration: &'static str,
    author: usize,
}

const DEPLOYS: [Deploy; 10] = [
    Deploy {
        id: "dpl_3a1f0",
        service: "porta",
        env: "[prod]",
        status: Status::Success,
        duration: "2m 14s",
        author: 0,
    },
    Deploy {
        id: "dpl_3a251",
        service: "aerarium",
        env: "[prod]",
        status: Status::Running,
        duration: "0m 48s",
        author: 1,
    },
    Deploy {
        id: "dpl_3a2b2",
        service: "index",
        env: "[staging]",
        status: Status::Success,
        duration: "4m 02s",
        author: 2,
    },
    Deploy {
        id: "dpl_3a313",
        service: "custos",
        env: "[prod]",
        status: Status::Failed,
        duration: "1m 37s",
        author: 3,
    },
    Deploy {
        id: "dpl_3a374",
        service: "praeco",
        env: "[canary]",
        status: Status::Success,
        duration: "1m 05s",
        author: 4,
    },
    Deploy {
        id: "dpl_3a3d5",
        service: "forum",
        env: "[prod]",
        status: Status::Success,
        duration: "3m 21s",
        author: 5,
    },
    Deploy {
        id: "dpl_3a436",
        service: "tabula",
        env: "[staging]",
        status: Status::Running,
        duration: "0m 12s",
        author: 0,
    },
    Deploy {
        id: "dpl_3a497",
        service: "scriptor",
        env: "[prod]",
        status: Status::Success,
        duration: "6m 44s",
        author: 6,
    },
    Deploy {
        id: "dpl_3a4f8",
        service: "vigil",
        env: "[canary]",
        status: Status::Success,
        duration: "0m 57s",
        author: 2,
    },
    Deploy {
        id: "dpl_3a559",
        service: "cursor",
        env: "[prod]",
        status: Status::Failed,
        duration: "2m 30s",
        author: 1,
    },
];

const WHEN: [&str; 15] = [
    "1m ago", "4m ago", "7m ago", "10m ago", "13m ago", "16m ago", "19m ago", "22m ago", "25m ago", "28m ago",
    "31m ago", "34m ago", "37m ago", "40m ago", "43m ago",
];

struct Author {
    name: &'static str,
    initials: &'static str,
    tone: Tone,
}

const AUTHORS: [Author; 7] = [
    Author {
        name: "marcus",
        initials: "MA",
        tone: Tone::Accent,
    },
    Author {
        name: "livia",
        initials: "LI",
        tone: Tone::Cyan,
    },
    Author {
        name: "titus",
        initials: "TI",
        tone: Tone::Pink,
    },
    Author {
        name: "julia",
        initials: "JU",
        tone: Tone::Yellow,
    },
    Author {
        name: "cassius",
        initials: "CA",
        tone: Tone::Good,
    },
    Author {
        name: "octavia",
        initials: "OC",
        tone: Tone::Blue,
    },
    Author {
        name: "decimus",
        initials: "DE",
        tone: Tone::Purple,
    },
];

const ACTIVITY: [(usize, &str, &str); 12] = [
    (0, "deployed porta to prod", "1 minute ago"),
    (3, "rolled back custos", "4 minutes ago"),
    (2, "opened incident #2041", "9 minutes ago"),
    (1, "scaled aerarium to xii", "14 minutes ago"),
    (4, "merged praeco #882", "22 minutes ago"),
    (5, "raised p99 alert threshold", "31 minutes ago"),
    (6, "rotated scriptor keys", "46 minutes ago"),
    (0, "resolved incident #2038", "1 hour ago"),
    (2, "wrote latency.rc", "2 hours ago"),
    (3, "added 2 to group wheel", "3 hours ago"),
    (4, "edited /etc/aerarium", "5 hours ago"),
    (1, "retired old cron", "6 hours ago"),
];
