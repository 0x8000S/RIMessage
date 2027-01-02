use Message::{GroupRef, MiniUser, UserRef};
use cpui::{Color, IconName};
use serde::{Deserialize, Serialize};

use crate::tool::{ActionR3, avatar_color, avatar_group_color, avatar_name_with_size, muted_row};

pub fn friend_req_card(ui: &mut cpui::Ui<'_>, user_mini: &impl MiniUser, token: &String, colors: &Vec<Color>) -> ActionR3 {
	let muted = muted_row(&ui.theme());
	return ui.container(muted).bg_muted().w_fill().p(12).gap(4).children(|ui| {
		return ui.row().w_fill().gap(4).children(|ui| {
			let fcolor = ui.theme().foreground;
			ui.avatar(&user_mini.get_name()).large().bg(avatar_color(user_mini, colors)).text_color(fcolor);
			ui.column().w_fill().gap_y(4).children(|ui| {
				avatar_name_with_size(ui, &user_mini.get_name(), 24);
				ui.text(format_args!("UID: {} · 请求添加你为好友", user_mini.get_uid())).muted();
			});
			ui.spacer();
			if ui.button("拒绝").clicked() {
				return ActionR3::DismissFriend(user_mini.get_uid())
			}
			if ui.button("同意").primary().clicked() {
				return ActionR3::SureFriend(user_mini.get_uid(), token.clone())
			}
			return ActionR3::None
		});
	});
}

pub fn group_invite_card(ui: &mut cpui::Ui<'_>, user_ref: &UserRef, group_ref: &GroupRef, token: &String, colors: &Vec<Color>) -> ActionR3 {
	let muted = muted_row(&ui.theme());
	return ui.container(muted).bg_muted().w_fill().p(12).gap(4).children(|ui| {
		return ui.row().w_fill().gap(4).children(|ui| {
			let fcolor = ui.theme().foreground;
			ui.avatar(&group_ref.name).large().bg(avatar_group_color(group_ref, colors)).text_color(fcolor);
			ui.column().w_fill().gap_y(4).children(|ui| {
				avatar_name_with_size(ui, &group_ref.name, 24);
				ui.text(format_args!("GID: {} · {}邀请你进入该群聊", group_ref.id, user_ref.get_name())).muted();
			});
			ui.spacer();
			if ui.button("拒绝").clicked() {
				return ActionR3::DismissInviteGroup(group_ref.clone(), user_ref.clone())
			}
			if ui.button("同意").primary().clicked() {
				return ActionR3::SureGroup(group_ref.clone(), token.clone())
			}
			return ActionR3::None
		});
	});
}

pub fn group_into_card(ui: &mut cpui::Ui<'_>, user_ref: &UserRef, group_ref: &GroupRef, colors: &Vec<Color>) -> ActionR3 {
	let muted = muted_row(&ui.theme());
	return ui.container(muted).bg_muted().w_fill().p(12).gap(4).children(|ui| {
		return ui.row().w_fill().gap(4).children(|ui| {
			let fcolor = ui.theme().foreground;
			ui.avatar(&group_ref.name).large().bg(avatar_group_color(group_ref, colors)).text_color(fcolor);
			ui.column().w_fill().gap_y(4).children(|ui| {
				avatar_name_with_size(ui, &group_ref.name, 24);
				ui.text(format_args!("UID: {} · 请求加入群聊: {}", user_ref.uid, group_ref.name)).muted();
			});
			ui.spacer();
			if ui.button("拒绝").clicked() {
				return ActionR3::DismissIntoGroup(user_ref.clone(), group_ref.clone())
			}
			if ui.button("同意").primary().clicked() {
				return ActionR3::SureIntoGroup(user_ref.clone(), group_ref.clone())
			}
			return ActionR3::None
		});
	});
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub enum RequestType {
	Friend(UserRef, String),
	Group(GroupRef, UserRef, String),
	IntoGroup(GroupRef, UserRef)
}

impl PartialEq for RequestType {
	fn eq(&self, other: &Self) -> bool {
		match &self {
			RequestType::Friend(x, _) => {
				if let RequestType::Friend(z, _) = &other {
					if x == z {
						return true
					}
					return false
				} else {
					return false;
				}
			}
			RequestType::Group(group_ref, user_ref, _) => {
				if let RequestType::Group(ig, iu, _) = &other {
					if group_ref == ig && (user_ref == iu || iu.uid == 0) {
						return true;
					} else {
						return false;
					}
				} else {
					return false;
				}
			}
			RequestType::IntoGroup(group_ref, user_ref) => {
				if let RequestType::IntoGroup(ig, iu) = &other {
					if group_ref == ig && (user_ref == iu) {
						return true;
					} else {
						return false;
					}
				} else {
					return false;
				}
			}
		}
	}
}

#[derive(Debug, Default, Deserialize, Serialize, Clone)]
pub struct RequestWaitList {
	wait: Vec<RequestType>
}

impl RequestWaitList {
	pub fn new() -> Self {
		Self {
			wait: Vec::new()
		}
	}
	pub fn add_request(&mut self, req: RequestType) {
		if self.wait.iter().find(|x| **x == req).is_none() {
			self.wait.push(req);
		}
	}
	pub fn remove_request(&mut self, req: RequestType) {
		let idx = self.wait.iter().position(|x| *x == req);
		if idx.is_some() {
			self.wait.remove(idx.unwrap());
		}
	}
	pub fn get_len(&self) -> usize {
		self.wait.len()
	}
}

pub struct Request {
	count: usize
}

impl Request {
	pub fn new() -> Self {
		Self {
			count: 0
		}
	}
	pub fn ui(&mut self, ui: &mut cpui::Ui<'_>, wait_list: &RequestWaitList, color: &Vec<Color>) -> ActionR3 {
		self.count = wait_list.wait.len();
		let mut msg = ActionR3::None;
		ui.column().fill().p(4).gap(4).children(|ui| {
			ui.title("请求").text_size(24);
			ui.separator();
			if wait_list.wait.is_empty() {
				ui.empty("还没有任何请求哦").description("静静等待吧").icon(IconName::Coffee);
				msg = ActionR3::None;
				return;
			}
			ui.scroll().flex_col().fill().p(4).gap(8).children(|ui| {
				for i in &wait_list.wait {
					match i {
						RequestType::Friend(user_ref, token) => {
							let ret = friend_req_card(ui, user_ref, token, color);
							if ActionR3::None != ret {
								msg = ret;
							}
						}
						RequestType::Group(group_ref, user_ref, token) => {
							let ret = group_invite_card(ui, user_ref, group_ref, &token, color);
							if ActionR3::None != ret {
								msg = ret;
							}
						}
						RequestType::IntoGroup(group_ref, user_ref) => {
							let ret = group_into_card(ui, user_ref, group_ref, color);
							if ActionR3::None != ret {
								msg = ret;
							}
						}
					}
				}
			});
		});
		msg
	}
}