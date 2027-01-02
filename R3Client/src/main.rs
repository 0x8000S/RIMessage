use cpui::{App, Options, Theme};

use crate::tool::get_accent;

mod login_view;
mod alert;
mod main_view;
mod tool;
mod search_view;
mod request_view;
mod chat_view;
mod group_view;

enum View {
    Login,
    Main
}

struct R3Client {
    view: View,
    login: Option<login_view::Login>,
    main: Option<main_view::Main>
}

impl Default for R3Client {
    fn default() -> Self {
        let args:Vec<String> = std::env::args().collect();
        if args.len() == 2 {
            Self {
                view: View::Login,
                login: Some(login_view::Login::new(args[1].clone())),
                main: None
            }
        } else {
            Self {
                view: View::Login,
                login: Some(login_view::Login::default()),
                main: None
            }
        }
    }
}

impl R3Client {
}

impl App for R3Client {
    fn ui(&mut self, ui: &mut cpui::Ui<'_>) {
        match &self.view {
            View::Login => {
                if let Some(v) = &mut self.login {
                    if v.ui(ui) {
                        let mut lg = self.login.take();
                        if let Some(l) = &mut lg {
                            self.main = Some(main_view::Main::new(l.req.try_clone().unwrap(), l.push.take().unwrap(), l.user.clone()));
                            self.view = View::Main;
                        }
                    }
                }
            }
            View::Main => {
                if let Some(v) = &mut self.main {
                    v.ui(ui)
                }
            }
        }
    }
}

fn main() -> Result<(), cpui::Error> {
    let mut opt = Options::new("R3Client").size(900, 700);
    if let Some(accent) = get_accent() {
        opt = opt.themes(
            Theme::light().with_accent(accent), 
            Theme::dark().with_accent(accent)
        );
    }
    cpui::run(opt, R3Client::default())
}
