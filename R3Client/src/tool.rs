use std::{collections::HashMap, error::Error, time::Duration};

use Message::{ChatMessage, GroupId, GroupPermission, GroupRef, GroupUnit, IsFriend, MiniUser, TargetAddress, UserId, UserInfo, UserRef, is_friend};
use cpui::{Color, IconName, Length, Style, Theme};
use serde::{Deserialize, Serialize};

use crate::request_view::RequestWaitList;

#[derive(Serialize, Deserialize, Default, Debug, Clone, PartialEq)]
pub enum ThemeMode {
	#[default]
	Auto,
	Light,
	Dark
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct RColor {
	r: f32,
	g: f32,
	b: f32,
	a: f32
}

impl RColor {
	pub fn to_color(&self) -> Color {
		Color {
			r: self.r,
			g: self.g,
			b: self.b,
			a: self.a
		}
	}
	pub fn from_color(c: Color) -> RColor {
		RColor { r: c.r, g: c.g, b: c.b, a: c.a }
	}
}

#[derive(Serialize, Deserialize, Default, Debug, Clone)]
pub struct CustomTheme {
	pub mode: ThemeMode,
	pub accent: Option<RColor>
}

pub fn save_data(uid: UserId, record: &RecordManagement, req_wait_list: &RequestWaitList, save_time: &Duration, theme: &CustomTheme) -> Result<(), Box<dyn Error>> {
	let data = DataUnion::new(record.clone(), req_wait_list.clone(), save_time.clone(), theme.clone());
	confy::store("R3Client", Some(format!("R3CUDF-{uid}").as_str()), data)?;
	Ok(())
}

pub fn load_data(uid: UserId) -> Result<DataUnion, Box<dyn Error>> {
	let data: DataUnion = confy::load("R3Client", Some(format!("R3CUDF-{uid}").as_str()))?;
	Ok(data)
}

#[derive(Debug, Serialize, Deserialize, Default, Clone)]
pub struct DataUnion {
	pub record: RecordManagement,
	pub req_wait_list: RequestWaitList,
	#[serde(default = "default_save_time")]
	pub save_time: Duration,
	#[serde(default)]
	pub theme: CustomTheme
}

fn default_save_time() -> Duration { 
	Duration::from_mins(1)
}

impl DataUnion {
	pub fn new(record: RecordManagement, req_wait_list: RequestWaitList, save_time: Duration, theme: CustomTheme) -> Self {
		Self {
			record,
			req_wait_list,
			save_time: save_time,
			theme
		}
	}
}

#[derive(Debug, Serialize, Deserialize, Default, Clone)]
pub struct RecordManagement {
	tap: HashMap<UserId, Vec<ChatMessage>>,
	group: HashMap<GroupId, Vec<ChatMessage>>,
	space: Vec<ChatMessage>,
	tap_notice_count: HashMap<UserId, usize>,
	group_notice_count: HashMap<GroupId, usize>
}

impl RecordManagement {
	pub fn new() -> Self {
		Self { 
			tap: HashMap::new(),
			group: HashMap::new(),
			space: Vec::new(),
			tap_notice_count: HashMap::new(),
			group_notice_count: HashMap::new()
		}
	}
	pub fn push_message(&mut self, uid: UserId, message: ChatMessage) {
		if let Some(count) = self.tap_notice_count.get_mut(&uid) {
			*count += 1;
		} else {
			self.tap_notice_count.insert(uid, 1);
		}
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
	pub fn push_group_message(&mut self, gid: GroupId, message: ChatMessage) {
		if let Some(count) = self.group_notice_count.get_mut(&gid) {
			*count += 1;
		} else {
			self.group_notice_count.insert(gid, 1);
		}
		match self.group.get_mut(&gid) {
			Some(x) => x.push(message),
			None => {self.group.insert(gid, vec![message]);}
		};
	}
	pub fn get_group_chat(&self, gid: GroupId) -> &Vec<ChatMessage> {
		match self.group.get(&gid) {
			Some(x) => x,
			None => &self.space
		}
	}
	pub fn remove_chat(&mut self, uid: UserId) {
		self.tap_notice_count.remove(&uid);
		self.tap.remove(&uid);
	}
	pub fn remove_group(&mut self, gid: GroupId) {
		self.group_notice_count.remove(&gid);
		self.group.remove(&gid);
	}
	pub fn get_chat_notice_count(&self, uid: UserId) -> usize {
		if let Some(count) = self.tap_notice_count.get(&uid) {
			*count
		} else {
			0
		}
	}
	pub fn get_chat_notice_sum_count(&self) -> usize {
		self.tap_notice_count.iter().map(|x| x.1).sum()
	}
	pub fn get_group_notice_count(&self, gid: GroupId) -> usize {
		if let Some(count) = self.group_notice_count.get(&gid) {
			*count
		} else {
			0
		}
	}
	pub fn get_group_notice_sum_count(&self) -> usize {
		self.group_notice_count.iter().map(|x| x.1).sum()
	}
	pub fn clear_group_notice(&mut self, gid: GroupId) {
		self.group_notice_count.remove(&gid);
	}
	pub fn clear_chat_notice(&mut self, uid: UserId) {
		self.tap_notice_count.remove(&uid);
	}
}

#[derive(PartialEq, Debug)]
pub enum ActionR3 {
	AddFriend(UserId),
	SureFriend(UserId, String),
	DismissFriend(UserId),
	ChatWith(UserRef),
	Send(TargetAddress, ChatMessage),
	RemoveFriend(UserId),
	CreateGroup(String),
	InviteGroup(GroupId, Vec<UserRef>),
	GetGroupMemberToGroupView(GroupId),
	SearchUserToSearchView(UserId),
	DismissInviteGroup(GroupRef, UserRef),
	SureGroup(GroupRef, String),
	GroupChangePermission(GroupId, UserId, GroupPermission),
	DismissGroup(GroupId),
	RemoveUnitFromGroup(GroupId, UserId),
	SwitchChatWith(UserId),
	IntoGroup(GroupId),
	SwitchGroupWith(GroupId),
	SureIntoGroup(UserRef, GroupRef),
	SearchGroupToSearchView(GroupId),
	DismissIntoGroup(UserRef, GroupRef),
	None
}


pub fn muted_row(theme: &Theme) -> Style {
	Style::row().rounded(theme.radius_lg).border(2, theme.border).bg(theme.muted)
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
					let background = ui.theme().accent_foreground;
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
					let background = ui.theme().muted_foreground;
					ui.text(&msg.message).text_color(background);
				});
			});
		});
	}
}

pub fn chat_group_card(ui: &mut cpui::Ui<'_>, group_ref: &GroupRef, click: bool, count: usize, colors: &Vec<Color>) -> bool {
	let t = ui.theme();
	let (_, con)= ui.row().when(click, |b| b.bg_muted()).rounded_tl_md().rounded_bl_md().rounded_tr_md().rounded_br_md().w_fill().p(4).gap(4).hover(|s| s.bg(t.muted)).children_with_response(|ui| {
		let fcolor = ui.theme().foreground;
		ui.avatar(&group_ref.name).large().bg(avatar_group_color(group_ref, colors)).text_color(fcolor);
		ui.column().w_fill().gap_y(4).children(|ui| {
			avatar_name(ui, &group_ref.name);
			ui.text(format_args!("{} 位成员", group_ref.user.len())).muted();
		});
		notice_badge(ui, count);
	});
	if con.clicked() {
		return true
	}
	false
}

pub fn group_user_card(ui: &mut cpui::Ui<'_>, gid: GroupId, group_user: &GroupUnit, current_group_user: &GroupUnit, current_user: &UserInfo, colors: &Vec<Color>) -> ActionR3 {
	let mut msg = ActionR3::None;
	let t = ui.theme();
	ui.row().rounded_tl_md().rounded_bl_md().rounded_tr_md().rounded_br_md().w_fill().p(4).gap(4).hover(|s| s.bg(t.muted)).children(|ui| {
		let fcolor = ui.theme().foreground;
		ui.avatar(&group_user.user.get_name()).large().bg(avatar_color(&group_user.user, colors)).text_color(fcolor);
		ui.column().w_fill().gap_y(4).children(|ui| {
			avatar_name(ui, &group_user.user.get_name());
			ui.text(format_args!("UID: {}", group_user.user.get_uid())).muted();
		});
		if group_user.permission == GroupPermission::All {
			ui.badge("群主").primary();
		}
		if group_user.permission == GroupPermission::Administrator {
			ui.badge("管理员").success();
		}
		ui.spacer();
		let isfriend = is_friend(current_user, group_user.user.uid);
		let isself = group_user.user.uid == current_user.uid;
		let levelup = !isself && (current_group_user.permission.is_all() || current_group_user.permission.is_admin()) && group_user.permission.is_chat();
		let leveldown = !isself && (current_group_user.permission.is_all() || current_group_user.permission.is_admin()) && group_user.permission.is_admin();
		let removeout = !isself && !group_user.permission.is_all() && !current_group_user.permission.is_chat();
		if levelup || leveldown || removeout || isfriend != IsFriend::Eq {
			let btn = ui.button("更多").icon(IconName::More).response();
			ui.dropdown_menu(&btn).children(|ui| {
				if isfriend == IsFriend::Yes {
					if ui.menu_item("聊天").icon(IconName::MessageSquare).clicked() {
						msg = ActionR3::SwitchChatWith(group_user.user.uid)
					}
				}
				if isfriend == IsFriend::No {
					if ui.menu_item("添加好友").icon(IconName::UserPlus).clicked() {
						msg = ActionR3::AddFriend(group_user.user.uid)
					}
				}
				if levelup {
					if ui.menu_item("提升权限").icon(IconName::ArrowUpRight).clicked() {
						msg = ActionR3::GroupChangePermission(gid, group_user.user.uid, GroupPermission::Administrator)
					}
				}
				if leveldown {
					if ui.menu_item("降级权限").icon(IconName::ArrowDownLeft).clicked() {
						msg = ActionR3::GroupChangePermission(gid, group_user.user.uid, GroupPermission::Chat)
					}
				}
				if removeout {
					if ui.menu_item("踢出").icon(IconName::UserMinus).danger().clicked() {
						msg = ActionR3::RemoveUnitFromGroup(gid, group_user.user.uid);
					}
				}
			});
		}
	});
	msg
}

pub fn chat_card(ui: &mut cpui::Ui<'_>, user_mimi: &impl MiniUser, click: bool, count: usize, colors: &Vec<Color>) -> bool {
	let t = ui.theme();
	let (_, con)= ui.row().when(click, |b| b.bg_muted()).rounded_tl_md().rounded_bl_md().rounded_tr_md().rounded_br_md().w_fill().p(4).gap(4).hover(|s| s.bg(t.muted)).children_with_response(|ui| {
		let fcolor = ui.theme().foreground;
		ui.avatar(&user_mimi.get_name()).large().bg(avatar_color(user_mimi, colors)).text_color(fcolor);
		ui.column().w_fill().gap_y(4).children(|ui| {
			avatar_name(ui, &user_mimi.get_name());
			ui.text(format_args!("UID: {}", user_mimi.get_uid())).muted();
		});
		notice_badge(ui, count);
	});
	if con.clicked() {
		return true
	}
	false
}

pub fn group_card(ui: &mut cpui::Ui<'_>, group_ref: &GroupRef, user: &UserInfo, colors: &Vec<Color>) -> ActionR3 {
	ui.card().w(280).h(240).p(32).gap(8).bg_muted().center().children(|ui| {
		let fcolor = ui.theme().foreground;
		ui.avatar(&group_ref.name).large().bg(avatar_group_color(group_ref, colors)).text_color(fcolor);
		avatar_name_with_size(ui, &group_ref.name, 24);
		ui.text(format_args!("GID: {}", group_ref.id)).muted();
		if user.exist_group(group_ref.id) {
			if ui.button("聊天").primary().clicked() {
				return ActionR3::SwitchGroupWith(group_ref.id)
			}
		} else {
			if ui.button("请求入群").primary().clicked() {
				return ActionR3::IntoGroup(group_ref.id)
			}
		}
		return ActionR3::None
	})
}

pub fn user_card(ui: &mut cpui::Ui<'_>, user_mimi: &impl MiniUser, other: &impl MiniUser, colors: &Vec<Color>) -> ActionR3 {
	ui.card().w(280).h(240).p(32).gap(8).bg_muted().center().children(|ui| {
		let fcolor = ui.theme().foreground;
		ui.avatar(other.get_name()).large().bg(avatar_color(other, colors)).text_color(fcolor);
		avatar_name_with_size(ui, &other.get_name(), 24);
		ui.text(format_args!("UID: {}", other.get_uid())).muted();
		match is_friend(user_mimi, other.get_uid()) {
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

pub fn avatar_group_color(group_ref: &GroupRef, colors: &Vec<Color>) -> Color {
	let name = &group_ref.name;
	colors [
		((name.len() + 
		(*name.as_bytes().get(0).unwrap_or_else(|| &0u8) as usize)) + group_ref.id as usize) % colors.len()
	]
	
}

pub fn avatar_color(user_mimi: &impl MiniUser, colors: &Vec<Color>) -> Color {
	let name = user_mimi.get_name();
	colors [
		((name.len() + 
		(*name.as_bytes().get(0).unwrap_or_else(|| &0u8) as usize)) + user_mimi.get_uid() as usize) % colors.len()
	]
}

pub fn avatar_nor(ui: &mut cpui::Ui<'_>, user_mimi: &impl MiniUser, colors: &Vec<Color>) {
	let fcolor = ui.theme().foreground;
	ui.avatar(user_mimi.get_name()).bg(avatar_color(user_mimi, colors)).text_color(fcolor);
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

pub fn get_accent() -> Option<Color> {
	if let Ok(theme) = system_theme::SystemTheme::new() {
		if let Ok(accent) = theme.get_accent() {
			return Some(Color {
				r: accent.red,
				g: accent.green,
				b: accent.blue,
				a: 1.0
			})
		}
	}
	None
}

pub fn notice_badge(ui: &mut cpui::Ui<'_>, count: usize) {
	if count > 0 {
		if count > 99 {
			ui.badge("99+").primary();
		} else {
			ui.badge(count).primary();
		}
	}
}

pub fn notice_badge_stack(ui: &mut cpui::Ui<'_>, count: usize) {
	if count > 0 {
		ui.row().p(4).w_fill().self_center().justify_end().children(|ui| {
			if count > 99 {
				ui.badge("99+").primary();
			} else {
				ui.badge(count).primary();
			}
		});
	}
}