use Message::ReturnNLoginReq;

pub struct CustomAlert {
    title: String,
    content: String,
    key: String,
    show_without_ui: bool
}

impl CustomAlert {
    pub fn new(key: String) -> Self {
        Self {
            title: String::new(),
            content: String::new(),
            key,
            show_without_ui: false
        }
    }
    pub fn show(&mut self, title: String, content: String, ui: &mut cpui::Ui<'_>) {
        self.title = title;
        self.content = content;
        ui.open_dialog(&self.key);
    }
    pub fn show_without_ui(&mut self, title: String, content: String) {
        self.title = title;
        self.content = content;
        self.show_without_ui = true
    }
    pub fn definition(&mut self, ui: &mut cpui::Ui<'_>) {
        ui.dialog(&self.key).title(&self.title).children(|ui| {
            ui.text(&self.content);
            if ui.button("知道了").self_end().primary().clicked() {
                ui.close_dialog(&self.key);
            }
        });
        if ui.dialog_dismissed(&self.key) {
            ui.open_dialog(&self.key);
        }
    }
    pub fn definition_without_ui(&mut self, ui: &mut cpui::Ui<'_>) {
        if self.show_without_ui {
            ui.open_dialog(&self.key);
        }
        ui.dialog(&self.key).title(&self.title).children(|ui| {
            ui.text(&self.content);
            if ui.button("知道了").self_end().primary().clicked() {
                ui.close_dialog(&self.key);
                self.show_without_ui = false;
            }
        });
        if ui.dialog_dismissed(&self.key) {
            ui.open_dialog(&self.key);
        }
    }
}

pub fn check_login_ret(ui: &mut cpui::Ui<'_>, text: String) -> Option<ReturnNLoginReq> {
	match serde_json::from_str(&text) {
		Ok(r) => return Some(r),
		Err(_) => {
			ui.open_dialog("ErrorExit");
			return None
		}
	};
}