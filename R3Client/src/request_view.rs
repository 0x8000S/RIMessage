use Message::{GroupRef, MiniUser, UserRef};
use cpui::{Color, IconName};

use crate::tool::{ActionR3, avatar_color, avatar_group_color, avatar_name_with_size, muted_row};

pub fn friend_req_card(ui: &mut cpui::Ui<'_>, user: &impl MiniUser, colors: &Vec<Color>) -> ActionR3 {
	let muted = muted_row(&ui.theme());
	return ui.container(muted).bg_muted().w_fill().p(12).gap(4).children(|ui| {
		return ui.row().w_fill().gap(4).children(|ui| {
			ui.avatar(&user.get_name()).large().bg(avatar_color(user, colors));
			ui.column().w_fill().gap_y(4).children(|ui| {
				avatar_name_with_size(ui, &user.get_name(), 24);
				ui.text(format_args!("UID: {} · 请求添加你为好友", user.get_uid())).muted();
			});
			ui.spacer();
			if ui.button("拒绝").clicked() {
				return ActionR3::DismissFriend(user.get_uid())
			}
			if ui.button("同意").primary().clicked() {
				return ActionR3::SureFriend(user.get_uid())
			}
			return ActionR3::None
		});
	});
}

pub fn group_invite_card(ui: &mut cpui::Ui<'_>, user: &UserRef, group: &GroupRef, colors: &Vec<Color>) -> ActionR3 {
	let muted = muted_row(&ui.theme());
	return ui.container(muted).bg_muted().w_fill().p(12).gap(4).children(|ui| {
		return ui.row().w_fill().gap(4).children(|ui| {
			ui.avatar(&group.name).large().bg(avatar_group_color(group, colors));
			ui.column().w_fill().gap_y(4).children(|ui| {
				avatar_name_with_size(ui, &group.name, 24);
				ui.text(format_args!("GID: {} · {}邀请你进入该群聊", group.id, user.get_name())).muted();
			});
			ui.spacer();
			if ui.button("拒绝").clicked() {
				return ActionR3::DismissInvitGroup(group.clone(), user.clone())
			}
			if ui.button("同意").primary().clicked() {
				return ActionR3::SureGroup(group.clone())
			}
			return ActionR3::None
		});
	});
}

#[derive(Debug)]
pub enum RequestType {
	Friend(UserRef),
	Group(GroupRef, UserRef)
}

impl PartialEq for RequestType {
	fn eq(&self, other: &Self) -> bool {
		match &self {
			RequestType::Friend(x) => {
				if let RequestType::Friend(z) = &other {
					if x == z {
						return true
					}
					return false
				} else {
					return false;
				}
			}
			RequestType::Group(g, u) => {
				if let RequestType::Group(ig, iu) = &other {
					if g == ig && (u == iu || iu.uid == 0) {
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

#[derive(Debug)]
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
}

pub struct Request {}

impl Request {
	pub fn new() -> Self {
		Self {}
	}
	pub fn ui(&mut self, ui: &mut cpui::Ui<'_>, wait_list: &RequestWaitList, color: &Vec<Color>) -> ActionR3 {
		if wait_list.wait.is_empty() {
			ui.empty("还没有任何请求哦").description("静静等待吧").icon(IconName::Coffee);
			return ActionR3::None;
		}
		let mut msg = ActionR3::None;
		ui.column().fill().p(4).gap(4).children(|ui| {
			ui.title("请求").text_size(24);
			dbg!(wait_list);
			ui.separator();
			ui.scroll().flex_col().fill().p(4).gap(8).children(|ui| {
				for i in &wait_list.wait {
					match i {
						RequestType::Friend(u) => {
							let ret = friend_req_card(ui, u, color);
							if ActionR3::None != ret {
								msg = ret;
							}
						}
						RequestType::Group(g, u) => {
							let ret = group_invite_card(ui, u, g, color);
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