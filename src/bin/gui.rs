use blit_demo::{Dashboard, gui};
use blit_desktop::{Application, Config, EventLoopProxy, Scope, cpu};

fn main() {
    blit_desktop::run::<App>(Config {
        title: "cursus".into(),
        width: 1600,
        height: 1000,
        graphics: cpu::Backend::new(gui::text_system(), cpu::Config::default()),
    })
    .unwrap();
}

struct App(Dashboard);

impl Application for App {
    type Input = ();
    type Graphics = cpu::Backend;

    fn new(_: EventLoopProxy<()>, _: Scope<Self>, _: &mut blit_desktop::DesktopContext<cpu::Backend>) -> Self {
        Self(Dashboard::default())
    }

    fn input(&mut self, _: ()) {}

    fn build(&mut self, ui: blit_desktop::Ui<'_, cpu::Backend>) {
        ui.build(&mut self.0);
    }
}
