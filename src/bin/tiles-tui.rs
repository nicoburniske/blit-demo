use blit::KeyboardEvent;
use blit_demo::tiles::Tiles;
use blit_widgets::interact;

fn main() -> std::io::Result<()> {
    let mut tiles = Tiles::default();
    blit_tui::run(|mut ui| {
        let quit = ui.interact(interact::keyboard(|event| match event {
            KeyboardEvent::Text('q') => Some(()),
            _ => None,
        }));
        if quit.is_some() {
            ui.context_mut().should_quit = true;
            return;
        }
        ui.build(&mut tiles);
    })
}
