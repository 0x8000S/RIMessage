use cpui::{App, Options, Theme};

use crate::{alert::CustomAlert, tool::{DataUnion, get_accent, load_data, save_data}};

mod login_view;
mod alert;
mod main_view;
mod tool;
mod search_view;
mod request_view;
mod chat_view;
mod group_view;
mod setting;

enum View {
    Login,
    Main
}

struct R3Client {
    view: View,
    login: Option<login_view::Login>,
    main: Option<main_view::Main>,
    msg: CustomAlert
}

impl Default for R3Client {
    fn default() -> Self {
        let args:Vec<String> = std::env::args().collect();
        if args.len() == 2 {
            Self {
                view: View::Login,
                login: Some(login_view::Login::new(args[1].clone())),
                main: None,
                msg: CustomAlert::new("TVMSG".to_string())
            }
        } else {
            Self {
                view: View::Login,
                login: Some(login_view::Login::default()),
                main: None,
                msg: CustomAlert::new("TVMSG".to_string())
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
                            let uid = l.user.uid;
                            let mainv = main_view::Main::new(l.req.try_clone().unwrap(), l.push.take().unwrap(), l.user.clone());
                            let data = match load_data(uid) {
                                Ok(d) => d,
                                Err(e) => {
                                    self.msg.show("读取用户数据文件失败".to_string(), format_args!("读取用户: {uid} 数据失败,改用默认数据\n{e}").to_string(), ui);
                                    DataUnion::default()
                                }
                            };
                            *mainv.record.lock().unwrap() = data.record;
                            *mainv.req_wait_list.lock().unwrap() = data.req_wait_list;
                            *mainv.save_time.lock().unwrap() = data.save_time;
                            *mainv.custom_theme.lock().unwrap() = data.theme;
                            self.main = Some(mainv);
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
        self.msg.definition(ui);
    }
    fn close_requested(&mut self, _window: cpui::Window) -> bool {
        if let Some(view) = &self.main {
            let uid = view.user.lock().unwrap().uid;
            let record = &*view.record.lock().unwrap();
            let req_wait_list = &*&view.req_wait_list.lock().unwrap();
            let save_time = &*view.save_time.lock().unwrap();
            let custom_theme = &*view.custom_theme.lock().unwrap();
            let _ = save_data(uid, record, req_wait_list, save_time, custom_theme);
        }    
        true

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
