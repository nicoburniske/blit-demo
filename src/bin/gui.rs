use blit::KeyboardEvent;
use blit_demo::{Dashboard, gui};
use blit_desktop::{Application, Config, DesktopContext, EventLoopProxy, TaskScope, cpu};
use blit_widget::interact;

fn main() {
    blit_desktop::run::<App>(Config {
        title: "cursus".into(),
        width: 1600,
        height: 1000,
        context: DesktopContext::new(cpu::Backend::new(gui::text_system(), cpu::Config::default())),
    })
    .unwrap();
}

struct App(Dashboard<f32>);

impl Application for App {
    type Input = ();
    type Graphics = cpu::Backend;
    type Context = DesktopContext<cpu::Backend>;

    fn new(_: EventLoopProxy<()>, _: TaskScope<Self>, _: &mut Self::Context) -> Self {
        Self(Dashboard::default())
    }

    fn input(&mut self, _: ()) {}

    fn build(&mut self, mut ui: blit::Ui<'_, Self::Context>) {
        let quit = ui.interact(interact::keyboard(|event| match event {
            KeyboardEvent::Text("q") => Some(()),
            _ => None,
        }));
        if quit.is_some() {
            ui.context_mut().quit = true;
            return;
        }
        ui.build(&mut self.0);
    }
}
