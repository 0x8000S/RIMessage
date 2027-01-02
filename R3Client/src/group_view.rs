
use std::sync::{Arc, Mutex};

use Message::{ChatMessage, GroupMember, GroupPermission, GroupRef, GroupUnit, MiniUser, TargetAddress, UserInfo, UserRef};
use cpui::{Color, IconName};

use crate::tool::{ActionR3, RecordManagement, avatar_color, avatar_name, chat_group_card, chat_message_ui, group_user_card};

pub fn user_choose_card(ui: &mut cpui::Ui<'_>, user: &impl MiniUser, click: bool, colors: &Vec<Color>) -> bool {
	let t = ui.theme();
	let (_, con)= ui.row().when(click, |b| b.bg_muted()).rounded_tl_md().rounded_bl_md().rounded_tr_md().rounded_br_md().w_fill().p(4).gap(4).hover(|s| s.bg(t.muted)).children_with_response(|ui| {
		let fcolor = ui.theme().foreground;
		ui.avatar(&user.get_name()).large().bg(avatar_color(user, colors)).text_color(fcolor);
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

pub struct ChooseUser {
	choose: Vec<UserRef>,
	show: bool
}

impl ChooseUser {
	fn new() -> Self {
		Self {
			choose: Vec::new(),
			show: false
		}
	}
	fn open(&mut self, ui: &mut cpui::Ui<'_>) {
		self.choose.clear();
		self.show = true;
		ui.open_dialog("ChooseUser");
	}
	fn popup_definition(&mut self, ui: &mut cpui::Ui<'_>, source: &Vec<UserRef>, difference_set: &Vec<GroupUnit>, colors: &Vec<Color>) -> bool {
		let mut set = false;
		if self.show {
			let render_data: Vec<_> = source.iter().filter(|x| difference_set.iter().find(|z| z.user.uid == x.uid).is_none()).collect();
			let render = !render_data.is_empty();
			ui.dialog("ChooseUser").title("选择入群人员").children(|ui| {
				return ui.column().w_fill().children(|ui| {
					ui.text(format_args!("已选择 {} 位", self.choose.len()));
					if !render {
						ui.empty("已经没有可选人员了").description("现在人全在这里了").icon(IconName::UserCheck);
					} else {
						ui.scroll().h(320).flex_col().w_fill().gap_y(8).children(|ui| {
							for u in render_data {
								if user_choose_card(ui, u, self.choose.contains(u), colors) {
									if let Some(idx) = &self.choose.iter().position(|x| x == u) {
										self.choose.remove(*idx);
									} else {
										self.choose.push(u.clone());
									}
								}
							}
						});
					}
					ui.row().w_fill().gap_x(4).children(|ui| {
						ui.spacer();
						if ui.button("关闭").clicked() {
							ui.close_dialog("ChooseUser");
							self.show = false;
						}
						if render {
							if ui.button("选择").when(self.choose.len() != 0, |s| s.primary()).clicked() {
								self.show = false;
								ui.close_dialog("ChooseUser");
								set = true;
							}
						}
					});
				});
			});
		}
		set
	}
}

pub struct Group{
	lsize: f32,
	pub chat_with: Arc<Mutex<GroupRef>>,
	pub member: Arc<Mutex<GroupMember>>,
	// chat_with_uid: Arc<Mutex<UserId>>,
	message: String,
	pub user_msg_down: Arc<Mutex<bool>>,
	create_group_name: String,
	choose_user: ChooseUser
}

impl Group {
	pub fn new() -> Self {
		Self {
			lsize: 0.4f32,
			chat_with: Arc::new(Mutex::new(GroupRef::default())),
			member: Arc::new(Mutex::new(GroupMember::new())),
			message: String::new(),
			user_msg_down: Arc::new(Mutex::new(false)),
			create_group_name: String::new(),
			choose_user: ChooseUser::new()
		}
	}
	pub fn ui(&mut self, ui: &mut cpui::Ui<'_>, user: &UserInfo, record: &RecordManagement, colors: &Vec<Color>) -> ActionR3
	{
		let mut msg = ActionR3::None;
		if self.chat_with.lock().unwrap().id == 0 {
			ui.close_dialog("GroupInfo");
		}
		if user.get_group().is_empty() {
			ui.empty("还没有加入任何群组呢").description("自己创一个?或是去往请求页面看看有没有新的邀请入群请求吧").icon(IconName::Users).children(|ui| {
				if ui.button("创建群聊").primary().clicked() {
					ui.open_dialog("CreateGroup");
				}
			});
		} else {
			ui.resizable(&mut self.lsize).min_rest(180).min(180)
				.first(|ui| {
					ui.column().fill().gap_y(4).children(|ui| {
						ui.row().p(4).w_fill().gap_x(4).children(|ui| {
							ui.title("群组").text_size(24);
							ui.spacer();
							if ui.button("创建群组").icon(IconName::Plus).clicked() {
								ui.open_dialog("CreateGroup");
							}
						});
						ui.separator();
						ui.scroll().fill().gap(12).p(4).fill().flex_col().children(|ui| {
							for i in user.get_group() {
								if chat_group_card(ui, &i, *self.chat_with.lock().unwrap() == i, record.get_group_notice_count(i.id), colors) {
									let is_eq = self.chat_with.lock().unwrap().id == i.id;
									if is_eq {
										*self.chat_with.lock().unwrap() = GroupRef::default();
										*self.member.lock().unwrap() = GroupMember::new()
									} else {
										*self.chat_with.lock().unwrap() = i.clone();
										*self.user_msg_down.lock().unwrap() = true;
										if i.id != self.member.lock().unwrap().id {
											*self.member.lock().unwrap() = GroupMember::new();
										}
									}
								}
							}
						});
					});
				})
				.second(|ui| {
					let is_ez = self.chat_with.lock().unwrap().id != 0;
					if is_ez {
						ui.column().p(4).fill().gap_y(4).children(|ui| {
							ui.column().fill().gap_y(4).p(4).children(|ui| {
								ui.row().w_fill().gap_x(4).children(|ui| {
									ui.title(&self.chat_with.lock().unwrap().name);
									ui.spacer();
									if ui.button("邀请好友").icon(IconName::Plus).clicked() {
										self.choose_user.open(ui);
									}
									if ui.button("更多").icon(IconName::More).clicked() {
										ui.open_dialog("GroupInfo");
									}
								});
	
								ui.separator();
								let down = *self.user_msg_down.lock().unwrap();
								ui.scroll().fill().when(down, |s| s.stick_to_end()).flex_col().gap(8).children(|ui| {
									let uid = self.chat_with.lock().unwrap().id;
									for c in record.get_group_chat(uid) {
										chat_message_ui(ui, c, c.sender.uid == user.uid, true, colors);
									}
								});
								ui.row().w_fill().gap_x(4).children(|ui| {
									if ui.text_input(&mut self.message).w_fill().submitted() {
										msg = ActionR3::Send(TargetAddress::Group(self.chat_with.lock().unwrap().id), ChatMessage { sender: user.to_ref(), message: self.message.clone() });
										self.message.clear();
									}
									if ui.button("发送").icon(IconName::Send).clicked() {
										msg = ActionR3::Send(TargetAddress::Group(self.chat_with.lock().unwrap().id), ChatMessage { sender: user.to_ref(), message: self.message.clone() });
										self.message.clear();
									}
								});
							});
						});
					} else {
						ui.empty("选中一个群组").description("来一起聊天吧").icon(IconName::MessageSquare);
					}
				});
				*self.user_msg_down.lock().unwrap() = false;
		}
		ui.dialog("CreateGroup").title("创建群聊").children(|ui| {
			ui.field("群名称").children(|ui| {
				ui.text_input(&mut self.create_group_name);
				ui.row().w_fill().children(|ui| {
					ui.spacer();
					if ui.button("创建").primary().clicked() {
						ui.close_dialog("CreateGroup");
						msg = ActionR3::CreateGroup(self.create_group_name.clone());
						self.create_group_name.clear();
					}
				});
			});
		});
		let gid = self.chat_with.lock().unwrap().id;
		let len = self.member.lock().unwrap().member.len();
		ui.sheet("GroupInfo").title("关于群").children(|ui| {
			ui.column().fill().p(4).gap(4).children(|ui| {
				if self.member.lock().unwrap().id != gid {
					msg = ActionR3::GetGroupMemberToGroupView(gid);
				} else {
					ui.text(format_args!("GID: {} · {} 位成员", gid, len));
					let member = self.member.lock().unwrap().member.clone();
					if let Some(gu) = member.iter().find(|x| x.user.uid == user.uid).clone() {
						ui.scroll().fill().gap_y(8).children(|ui| {
							for u in &member {
								let action = group_user_card(ui, gid, u, gu, user, colors);
								if action != ActionR3::None {
									msg = action;
								}
							}
						});
						let per = {
							if let Some(u) = self.member.lock().unwrap().member.iter().find(|x| x.user.uid == user.uid) {
								u.permission.clone()
							} else {
								GroupPermission::Chat
							}
						};
						if !per.is_all() {
							if ui.button("退出该群聊").icon(IconName::UserMinus).w_fill().clicked() {
								msg = ActionR3::RemoveUnitFromGroup(gid, user.uid);
							}
						} else {
							if ui.button("解散群聊").icon(IconName::Eraser).w_fill().danger().clicked() {
								ui.close_dialog("GroupInfo");
								msg = ActionR3::DismissGroup(gid);
							}
						}
					}
				}
			});
			
		});
		if self.member.lock().unwrap().id != gid {
			msg = ActionR3::GetGroupMemberToGroupView(gid);
		}
		if self.choose_user.popup_definition(ui, &user.friend, &self.member.lock().unwrap().member, colors) {
			let req = self.choose_user.choose.clone();
			msg = ActionR3::InviteGroup(gid, req);
		}
		msg
	}
}