use std::sync::{Arc, Mutex};

use Message::{ChatMessage, TargetAddress, UserInfo, UserRef};
use cpui::{Color, IconName};

use crate::tool::{ActionR3, RecordManagement, chat_card, chat_message_ui};



pub struct Chat{
	lsize: f32,
	pub caht_with: Arc<Mutex<UserRef>>,
	// chat_with_uid: Arc<Mutex<UserId>>,
	message: String,
	pub user_msg_down: Arc<Mutex<bool>>
}

impl Chat {
	pub fn new() -> Self {
		Self {
			lsize: 0.4f32,
			caht_with: Arc::new(Mutex::new(UserRef::default())),
			message: String::new(),
			user_msg_down: Arc::new(Mutex::new(false))
		}
	}
	pub fn ui(&mut self, ui: &mut cpui::Ui<'_>, user: &UserInfo, record: &RecordManagement, colors: &Vec<Color>) -> ActionR3
	{
		let mut msg = ActionR3::None;
		if user.get_friend().is_empty() {
			ui.empty("还没有好友呢").description("去请求页面上看看有没有新的好友吧").icon(IconName::UserPlus);
			return ActionR3::None;
		}
		// user_card(ui, &self.user, colors);
		ui.resizable(&mut self.lsize).min_rest(180).min(180)
			.first(|ui| {
				ui.column().fill().p(4).gap_y(4).children(|ui| {
					// ui.row().p(4).gap_y(4).children(|ui| {
						ui.title("聊天").text_size(24);
					// });
					ui.separator();
					ui.scroll().fill().gap(12).p(4).fill().flex_col().children(|ui| {
						for i in user.get_friend() {
							if chat_card(ui, &i, *self.caht_with.lock().unwrap() == i, colors) {
								let is_eq = *self.caht_with.lock().unwrap() == i;
								if is_eq {
									self.caht_with = Arc::new(Mutex::new(UserRef::default()));
								} else {
									*self.caht_with.lock().unwrap() = i.clone();
									*self.user_msg_down.lock().unwrap() = true;
								}
							}
						}
					});
				});
			})
			.second(|ui| {
				let is_ez = self.caht_with.lock().unwrap().uid != 0;
				if is_ez {
					ui.column().p(4).fill().gap_y(4).children(|ui| {
						ui.column().fill().gap_y(4).p(4).children(|ui| {
							ui.row().w_fill().children(|ui| {
								ui.title(&self.caht_with.lock().unwrap().name);
								ui.spacer();
								let btn = ui.button("更多").icon(IconName::More).response();
								ui.dropdown_menu(&btn).children(|ui| {
									if ui.menu_item("删除").icon(IconName::Trash).danger().clicked() {
										msg = ActionR3::RemoveFriend(self.caht_with.lock().unwrap().uid);
									}
								});
							});

							ui.separator();
							let down = *self.user_msg_down.lock().unwrap();
							ui.scroll().fill().when(down, |s| s.stick_to_end()).flex_col().gap(8).children(|ui| {
								if down {
									println!("Should be down");
								}
								let uid = self.caht_with.lock().unwrap().uid;
								for c in record.get_chat(uid) {
									chat_message_ui(ui, c, c.sender.uid == user.uid, false, colors);
								}
							});
							ui.row().w_fill().gap_x(4).children(|ui| {
								if ui.text_input(&mut self.message).w_fill().submitted() {
									msg = ActionR3::Send(TargetAddress::User(self.caht_with.lock().unwrap().uid), ChatMessage { sender: user.to_ref(), message: self.message.clone() });
									self.message.clear();
								}
								if ui.button("发送").icon(IconName::Send).clicked() {
									msg = ActionR3::Send(TargetAddress::User(self.caht_with.lock().unwrap().uid), ChatMessage { sender: user.to_ref(), message: self.message.clone() });
									self.message.clear();
								}
							});
						});
					});
				} else {
					ui.empty("选中一个好友").description("来一起聊天吧").icon(IconName::MessageSquare);
				}
			});
			*self.user_msg_down.lock().unwrap() = false;
		// ui.empty("还没有好友呢").icon(IconName::UserPlus).description("去往请求页面看看有没有新的好友吧");
		// println!("{msg:?}");
		msg
	}
}