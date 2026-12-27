use std::collections::HashMap;

use Message::{ChatMessage, GroupId, GroupPermission, GroupRef, GroupUnit, IsFriend, MiniUser, TargetAddress, UserId, UserRef, is_friend};
use cpui::{Color, IconName, Length, Style, Theme};

#[derive(Debug)]
pub struct RecordManagement {
	tap: HashMap<UserId, Vec<ChatMessage>>,
	group: HashMap<GroupId, Vec<ChatMessage>>,
	space: Vec<ChatMessage>
}

impl RecordManagement {
	pub fn new() -> Self {
		Self { 
			tap: HashMap::new(),
			group: HashMap::new(),
			space: Vec::new()
		}
	}
	pub fn push_message(&mut self, uid: UserId, message: ChatMessage) {
		match self.tap.get_mut(&uid) {
			Some(x) => x.push(message),
			None => {self.tap.insert(uid, vec![message]);}
		};
	}
	pub fn get_chat(&self, uid: UserId) -> &Vec<ChatMessage> {
		match self.tap.get(&uid) {
			Some(x) => x,
			None => &self.space
		}
	}
	pub fn push_group_message(&mut self, uid: GroupId, message: ChatMessage) {
		match self.group.get_mut(&uid) {
			Some(x) => x.push(message),
			None => {self.group.insert(uid, vec![message]);}
		};
	}
	pub fn get_group_chat(&self, uid: GroupId) -> &Vec<ChatMessage> {
		match self.group.get(&uid) {
			Some(x) => x,
			None => &self.space
		}
	}
	pub fn remove_chat(&mut self, uid: UserId) {
		self.tap.remove(&uid);
	}
}

#[derive(PartialEq, Debug)]
pub enum ActionR3 {
	AddFriend(UserId),
	SureFriend(UserId),
	DismissFriend(UserId),
	ChatWith(UserRef),
	Send(TargetAddress, ChatMessage),
	RemoveFriend(UserId),
	CreateGroup(String),
	InviteGroup(GroupId, Vec<UserRef>),
	GetGroupMemberToGroupView(GroupId),
	SearchUserToSearchView(UserId),
	DismissInvitGroup(GroupRef, UserRef),
	SureGroup(GroupRef),
	GroupChangePermission(GroupId, UserId, GroupPermission),
	DismissGroup(GroupId),
	RemoveUnitFromGroup(GroupId, UserId),
	None
}

pub fn muted_col(theme: &Theme) -> Style {
	Style::column().rounded(theme.radius_lg).border(2, theme.border).bg(theme.muted)
}

pub fn muted_row(theme: &Theme) -> Style {
	Style::row().rounded(theme.radius_lg).border(2, theme.border).bg(theme.muted)
}

pub fn accent_col(theme: &Theme) -> Style {
	Style::column().rounded(theme.radius_lg).bg(theme.secondary_foreground)
}

pub fn accent_row(theme: &Theme) -> Style {
	Style::row().rounded(theme.radius_lg).bg(theme.accent_hover)
}

pub fn chat_message_ui(ui: &mut cpui::Ui<'_>, msg: &ChatMessage, is_self: bool, show_username: bool, colors: &Vec<Color>) {
	if is_self {
		ui.row().w_fill().items_end().gap_x(4).children(|ui| {
			ui.spacer();
			ui.column().gap_y(4).children(|ui| {
				if show_username {
					avatar_name_muted(ui, &msg.sender.name);
				}
				ui.container(accent_row(&ui.theme())).p(8).children(|ui| {
					let background = ui.theme().background;
					ui.text(&msg.message).text_color(background);
				});
			});
			avatar_nor(ui, &msg.sender, colors);
		});
	} else {
		ui.row().w_fill().gap_x(4).children(|ui| {
			avatar_nor(ui, &msg.sender, colors);
			ui.column().gap_y(4).children(|ui| {
				if show_username {
					avatar_name_muted(ui, &msg.sender.name);
				}
				ui.container(muted_row(&ui.theme())).p(8).children(|ui| {
					ui.text(&msg.message);
				});
			});
		});
	}
}

pub fn chat_group_card(ui: &mut cpui::Ui<'_>, group: &GroupRef, click: bool, colors: &Vec<Color>) -> bool {
	let t = ui.theme();
	let (_, con)= ui.row().when(click, |b| b.bg_muted()).rounded_tl_md().rounded_bl_md().rounded_tr_md().rounded_br_md().w_fill().p(4).gap(4).hover(|s| s.bg(t.muted)).children_with_response(|ui| {
		ui.avatar(&group.name).large().bg(avatar_group_color(group, colors));
		ui.column().w_fill().gap_y(4).children(|ui| {
			avatar_name(ui, &group.name);
			ui.text(format_args!("{} 位成员", group.user.len())).muted();
		});
	});
	if con.clicked() {
		return true
	}
	false
}

pub fn group_user_card(ui: &mut cpui::Ui<'_>, gid: GroupId, user: &GroupUnit, yo: &GroupUnit, colors: &Vec<Color>) -> ActionR3 {
	let mut msg = ActionR3::None;
	let t = ui.theme();
	ui.row().rounded_tl_md().rounded_bl_md().rounded_tr_md().rounded_br_md().w_fill().p(4).gap(4).hover(|s| s.bg(t.muted)).children(|ui| {
		ui.avatar(&user.user.get_name()).large().bg(avatar_color(&user.user, colors));
		ui.column().w_fill().gap_y(4).children(|ui| {
			avatar_name(ui, &user.user.get_name());
			ui.text(format_args!("UID: {}", user.user.get_uid())).muted();
		});
		if user.permission == GroupPermission::All {
			ui.badge("群主").primary();
		}
		if user.permission == GroupPermission::Administrator {
			ui.badge("管理员").success();
		}
		ui.spacer();
		let levelup = (yo.permission.is_all() || yo.permission.is_admin()) && user.permission.is_chat();
		let leveldown = (yo.permission.is_all() || yo.permission.is_admin()) && user.permission.is_admin();
		let removeout = !user.permission.is_all() && !yo.permission.is_chat();
		
		if levelup || leveldown || removeout {
			let btn = ui.button("更多").icon(IconName::More).response();
			ui.dropdown_menu(&btn).children(|ui| {
				if levelup {
					if ui.menu_item("提升权限").clicked() {
						msg = ActionR3::GroupChangePermission(gid, user.user.uid, GroupPermission::Administrator)
					}
				}
				if leveldown {
					if ui.menu_item("降级权限").clicked() {
						msg = ActionR3::GroupChangePermission(gid, user.user.uid, GroupPermission::Chat)
					}
				}
				if removeout {
					if ui.menu_item("踢出").danger().clicked() {
						msg = ActionR3::RemoveUnitFromGroup(gid, user.user.uid);
					}
				}
			});
		}
	});
	msg
}

pub fn chat_card(ui: &mut cpui::Ui<'_>, user: &impl MiniUser, click: bool, colors: &Vec<Color>) -> bool {
	let t = ui.theme();
	let (_, con)= ui.row().when(click, |b| b.bg_muted()).rounded_tl_md().rounded_bl_md().rounded_tr_md().rounded_br_md().w_fill().p(4).gap(4).hover(|s| s.bg(t.muted)).children_with_response(|ui| {
		ui.avatar(&user.get_name()).large().bg(avatar_color(user, colors));
		ui.column().w_fill().gap_y(4).children(|ui| {
			avatar_name(ui, &user.get_name());
			ui.text(format_args!("UID: {}", user.get_uid())).muted();
		});
	});
	if con.clicked() {
		return true
	}
	false
}

pub fn group_req_card(ui: &mut cpui::Ui<'_>, user: &impl MiniUser, group: &GroupRef, colors: &Vec<Color>) -> ActionR3 {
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

pub fn group_invite_card(ui: &mut cpui::Ui<'_>, user: &impl MiniUser, colors: &Vec<Color>) -> ActionR3 {
	let muted = muted_row(&ui.theme());
	return ui.container(muted).bg_muted().w_fill().p(12).gap(4).children(|ui| {
		return ui.row().w_fill().gap(4).children(|ui| {
			ui.avatar(&user.get_name()).large().bg(avatar_color(user, colors));
			ui.column().w_fill().gap_y(4).children(|ui| {
				avatar_name_with_size(ui, &user.get_name(), 24);
				ui.text(format_args!("GID: {} · ", user.get_uid())).muted();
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



pub fn user_card(ui: &mut cpui::Ui<'_>, user: &impl MiniUser, other: &impl MiniUser, colors: &Vec<Color>) -> ActionR3 {
	ui.card().w(280).h(240).p(32).gap(8).bg_muted().center().children(|ui| {
		ui.avatar(other.get_name()).large().bg(avatar_color(other, colors));
		avatar_name_with_size(ui, &other.get_name(), 24);
		ui.text(format_args!("UID: {}", other.get_uid())).muted();
		match is_friend(user, other.get_uid()) {
			IsFriend::Yes => {
				if ui.button("聊天").primary().clicked() {
					return ActionR3::ChatWith(other.get_ref())
				}
			}
			IsFriend::No => {
				if ui.button("添加好友").primary().clicked() {
					return ActionR3::AddFriend(other.get_uid())
				}
			}
			IsFriend::Eq => {}
		}
		return ActionR3::None
	})
}

pub fn avatar_group_color(group: &GroupRef, colors: &Vec<Color>) -> Color {
	let name = &group.name;
	colors [
		((name.len() + 
		(*name.as_bytes().get(0).unwrap_or_else(|| &0u8) as usize)) + group.id as usize) % colors.len()
	]
	
}

pub fn avatar_color(user: &impl MiniUser, colors: &Vec<Color>) -> Color {
	let name = user.get_name();
	colors [
		((name.len() + 
		(*name.as_bytes().get(0).unwrap_or_else(|| &0u8) as usize)) + user.get_uid() as usize) % colors.len()
	]
}

pub fn avatar_large(ui: &mut cpui::Ui<'_>, user: &impl MiniUser, colors: &Vec<Color>) {
	ui.avatar(user.get_name()).large().bg(avatar_color(user, colors));
}

pub fn avatar_nor(ui: &mut cpui::Ui<'_>, user: &impl MiniUser, colors: &Vec<Color>) {
	ui.avatar(user.get_name()).bg(avatar_color(user, colors));
}

pub fn avatar_name_with_size(ui: &mut cpui::Ui<'_>, name: &String, text_size: impl Length) {
	ui.text(name).font_bold().truncate().tooltip(name).text_size(text_size);
}

pub fn avatar_name_muted(ui: &mut cpui::Ui<'_>, name: &String) {
	ui.text(name).font_bold().truncate().muted().tooltip(name);
}

pub fn avatar_name(ui: &mut cpui::Ui<'_>, name: &String) {
	ui.text(name).font_bold().truncate().tooltip(name);
}