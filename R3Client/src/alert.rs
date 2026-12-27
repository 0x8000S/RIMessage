use Message::ReturnNLoginReq;

pub struct CustomAlert {
    title: String,
    content: String,
}

impl CustomAlert {
    pub fn new() -> Self {
        Self {
            title: String::new(),
            content: String::new()
        }
    }
    pub fn show(&mut self, title: String, content: String, ui: &mut cpui::Ui<'_>) {
        self.title = title;
        self.content = content;
        ui.open_dialog("Custom");
    }
    pub fn definition(&mut self, ui: &mut cpui::Ui<'_>) {
        ui.dialog("Custom").title(&self.title).children(|ui| {
            ui.text(&self.content);
            if ui.button("知道了").self_end().primary().clicked() {
                ui.close_dialog("Custom");
            }
        });
        if ui.dialog_dismissed("Custom") {
            ui.open_dialog("Custom");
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