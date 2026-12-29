use Message::{GroupRef, UserId, UserInfo, UserRef};
use cpui::{Color, IconName};

use crate::tool::{ActionR3, group_card, user_card};

#[derive(PartialEq)]
enum SearchType {
	User,
	Group
}

pub struct Search {
	search: String,
	search_user: Option<UserRef>,
	search_group: Option<GroupRef>,
	user_clicked: bool,
	group_clicked: bool,
	search_type: SearchType
}

impl Search {
	pub fn new() -> Self {
		Self {
			search: String::new(),
			search_user: None,
			user_clicked: false,
			search_type: SearchType::User,
			search_group: None,
			group_clicked: false
		}
	}
	pub fn ui(&mut self, ui: &mut cpui::Ui<'_>, user: &UserInfo, colors: &Vec<Color>) -> ActionR3 {
		let msg = ui.column().gap(4).p(4).fill().children(|ui| {
			let mut search_btn = None;
			ui.text("搜索").font_bold().text_size(24);
			ui.separator();
			ui.row().w_fill().gap(4).children(|ui| {
				ui.text_input(&mut self.search);
				ui.segmented(&mut self.search_type).aria_label("搜索类型").children(|group| {
					group.item(SearchType::User, "用户");
					group.item(SearchType::Group, "群组");
				});
				search_btn = Some(ui.button("搜索").icon(IconName::Search).response());
			});
			return ui.column().fill().center().children(|ui| {
				let mut msg = ActionR3::None;
				match &self.search_type {
					SearchType::User => {
						if let Some(user_ref) = &self.search_user {
							msg = user_card(ui, user, user_ref, colors);
						} else {
							if !self.search.is_empty() && self.user_clicked {
								ui.empty("未找到该用户").description("再核对一下UID吧").icon(IconName::User);
							}
						}
					}
					SearchType::Group => {
						if let Some(group_ref) = &self.search_group {
							msg = group_card(ui, group_ref, user, colors);
						} else {
							if !self.search.is_empty() && self.group_clicked {
								ui.empty("未找到指定的群组").description("再核对一下GID吧").icon(IconName::Users);
							}
						}
					}
				}
				if search_btn.is_some() {
					if search_btn.unwrap().clicked() {
						if let Ok(num) = self.search.parse::<u64>() {
							match &self.search_type {
								SearchType::User => {
									msg = ActionR3::SearchUserToSearchView(num)
								}
								SearchType::Group => {
									msg = ActionR3::SearchGroupToSearchView(num)
								}
							}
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
		self.user_clicked = true;
		self.search_user = user;
	}
	pub fn take_group(&mut self, group_ref_opt: Option<GroupRef>) {
		self.group_clicked = true;
		self.search_group = group_ref_opt;
	}
}