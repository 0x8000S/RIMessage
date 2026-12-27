use Message::{UserId, UserInfo, UserRef};
use cpui::{Color, IconName};

use crate::tool::{ActionR3, user_card};



pub struct Search {
	search: String,
	search_user: Option<UserRef>,
	clicked: bool
}

impl Search {
	pub fn new() -> Self {
		Self {
			search: String::new(),
			search_user: None,
			clicked: false
		}
	}
	pub fn ui(&mut self, ui: &mut cpui::Ui<'_>, user: &UserInfo, colors: &Vec<Color>) -> ActionR3 {
		let msg = ui.column().gap(4).p(4).fill().children(|ui| {
			let mut search_btn = None;
			ui.text("搜索").font_bold().text_size(24);
			ui.separator();
			ui.row().w_fill().gap(4).children(|ui| {
				ui.text_input(&mut self.search);
				search_btn = Some(ui.button("搜索").icon(IconName::Search).response());
			});
			return ui.column().fill().center().children(|ui| {
				let mut msg = ActionR3::None;
				if let Some(u) = &self.search_user {
					msg = user_card(ui, user, u, colors);
				} else {
					if !self.search.is_empty() && self.clicked {
						ui.empty("未找到该用户").description("再核对一下UID吧").icon(IconName::User);
					}
				}
				if search_btn.is_some() {
					if search_btn.unwrap().clicked() {
						if let Ok(num) = self.search.parse::<UserId>() {
							msg = ActionR3::SearchUserToSearchView(num);
						} else {
							ui.open_dialog("IdTypeError");
						}
					}
				}
				msg
			});
		});
		
		ui.dialog("IdTypeError").title("Id输入有误").children(|ui| {
			ui.text("请检查你的Id输入是否为数字");
			ui.row().w_fill().children(|ui| {
				ui.spacer();
				if ui.button("关闭").danger().clicked() {
					ui.close_dialog("IdTypeError");
				}
			});
		});
		msg
	}
	pub fn take_user(&mut self, user: Option<UserRef>) {
		self.clicked = true;
		if let Some(u) = user {
				self.search_user = Some(u);
		} else {
			self.search_user = None;
		}
	}
}