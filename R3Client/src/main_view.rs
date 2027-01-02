use std::{io::{BufRead, BufReader}, net::TcpStream, sync::{Arc, Mutex}, thread::{self, sleep}, time::Duration};

use Message::{FromAddress, GroupId, GroupMember, GroupRef, IsFriend, NPushStream, NReq, NReqSigle, NReturnReq, TargetAddress, UserInfo, UserRef, get_group_member, get_group_ref, get_user_ref, is_friend, send, send_receive};
use cpui::{Color, IconName, Theme};

use crate::{alert::CustomAlert, chat_view::Chat, group_view::Group, request_view::{Request, RequestType, RequestWaitList}, search_view::Search, setting::Setting, tool::{ActionR3, CustomTheme, RecordManagement, ThemeMode, avatar_color, avatar_name, get_accent, notice_badge_stack, save_data}};

#[derive(PartialEq, Eq)]
enum MainViewSubView {
	Chat,
	Group,
	Find,
	Request,
	Setting
}



pub struct Main {
	pub req: TcpStream,
	pub push: Option<TcpStream>,
	pub user: Arc<Mutex<UserInfo>>,
	sub_view: MainViewSubView,
	profile_color: Vec<Color>,
	search_view: Search,
	sync_thread: bool,
	pub req_wait_list: Arc<Mutex<RequestWaitList>>,
	request_view: Request,
	pub record: Arc<Mutex<RecordManagement>>,
	chat_view: Chat,
	group_view: Group,
	pub save_time: Arc<Mutex<Duration>>,
	save_error_msg: Arc<Mutex<CustomAlert>>,
	setting_view: Setting,
	pub custom_theme: Arc<Mutex<CustomTheme>>,
	def_accent: Color,
	profile_color_dark: Vec<Color>
}

impl Main {
	pub fn new(req: TcpStream, push: TcpStream, user: UserInfo) -> Self {
		Self {
			req,
			push:Some(push),
			user: Arc::new(Mutex::new(user)),
			sub_view: MainViewSubView::Chat,
			profile_color: vec![
				Color::hex(0xffb7b2),
				Color::hex(0xffdac1),
				Color::hex(0xe2f0cb),
				Color::hex(0xb5ead7),
				Color::hex(0xc7ceea),
				Color::hex(0xf8f9fa)
			],
			search_view: Search::new(),
			sync_thread: false,
			req_wait_list: Arc::new(Mutex::new(RequestWaitList::new())),
			request_view: Request::new(),
			record: Arc::new(Mutex::new(RecordManagement::new())),
			chat_view: Chat::new(),
			group_view: Group::new(),
			save_time: Arc::new(Mutex::new(Duration::from_mins(1))),
			save_error_msg: Arc::new(Mutex::new(CustomAlert::new("SaveError".to_string()))),
			setting_view: Setting::new(),
			custom_theme: Arc::new(Mutex::new(CustomTheme::default())),
			def_accent: Color::hex(0xFFFFFF),
			profile_color_dark: vec![
				Color::hex(0x705454),
				Color::hex(0x70625a),
				Color::hex(0x656a5e),
				Color::hex(0x546862),
				Color::hex(0x5a5d6a),
				Color::hex(0x6d6d70),
			],
		}
	}
	pub fn sync(ui: &mut cpui::Ui<'_>, mut req: TcpStream, push: TcpStream, user: Arc<Mutex<UserInfo>>, wait_list: Arc<Mutex<RequestWaitList>>, record: Arc<Mutex<RecordManagement>>, chat_down: Arc<Mutex<bool>>, chat_with: Arc<Mutex<UserRef>>, group_with: Arc<Mutex<GroupRef>>, group_member: Arc<Mutex<GroupMember>>, group_down: Arc<Mutex<bool>>) {
		let wake = ui.waker();
		thread::spawn(move || {
			let mut reader = BufReader::new(push);
			loop {
				let mut msg = String::new();
				match reader.read_line(&mut msg) {
					Ok(0) => break,
					Err(_) => break,
					_ => ()
				}
				let msg: NPushStream = serde_json::from_str(msg.as_str()).unwrap();
				match msg {
					NPushStream::AddFriendReq(uid, token) => {
						if let Some(user_ref) = get_user_ref(&mut req, uid) {
							wait_list.lock().unwrap().add_request(RequestType::Friend(user_ref, token));
							wake.wake();
						}
					},
					NPushStream::SureFriendReq(uid) => {
						if let Some(user_ref) = get_user_ref(&mut req, uid) {
							user.lock().unwrap().add_friend(user_ref);
							wake.wake();
						}
					}
					NPushStream::Send(sender, msg) => {
						match sender {
							FromAddress::User(uid) => {
								record.lock().unwrap().push_message(uid, msg);
								if chat_with.lock().unwrap().uid == uid {
									*chat_down.lock().unwrap() = true;
								}
							},
							FromAddress::Group(gid, _uid) => {
								record.lock().unwrap().push_group_message(gid, msg);
								if group_with.lock().unwrap().id == gid {
									*group_down.lock().unwrap() = true;
								}
							}
						}
						wake.wake();
					}
					NPushStream::RemoveFriend(remover) => {
						user.lock().unwrap().remove_friend_uid(remover);
						record.lock().unwrap().remove_chat(remover);
						if chat_with.lock().unwrap().uid == remover {
							*chat_with.lock().unwrap() = UserRef::default();
						}
						wake.wake();
					}
					NPushStream::InviteGroupReq(uid, gid, token) => {
						if let Some(user_ref) = get_user_ref(&mut req, uid) {
							wait_list.lock().unwrap().add_request(RequestType::Group(gid, user_ref, token));
							wake.wake();
						}
					}
					NPushStream::SureGroupReq(uid, gid) => {
						if let Some(group_ref) = get_group_ref(&mut req, gid) {
							if uid == user.lock().unwrap().uid {
								user.lock().unwrap().add_group(group_ref.clone());
								wait_list.lock().unwrap().remove_request(RequestType::Group(group_ref.clone(), UserRef::default(), String::new()));
							}
							user.lock().unwrap().update_group(gid, Some(group_ref.clone()));
							if group_with.lock().unwrap().id == gid {
								*group_with.lock().unwrap() = group_ref;
								if let Some(gm) = get_group_member(&mut req, gid) {
									*group_member.lock().unwrap() = gm;
								}
							}
						}
						wake.wake();
					}
					NPushStream::UpdateGroup(gid, group_header_opt) => {
						if let Some(group_header) = group_header_opt {
							let exist_group = user.lock().unwrap().exist_group(gid);
							if !exist_group {
								user.lock().unwrap().add_group(group_header.to_ref());
							}
							user.lock().unwrap().update_group(gid, Some(group_header.to_ref()));
							if group_with.lock().unwrap().id == gid {
								*group_with.lock().unwrap() = group_header.to_ref();
								*group_member.lock().unwrap() = GroupMember {
									id: gid,
									member: group_header.user.clone()
									}
								}
						} else {
							record.lock().unwrap().remove_group(gid);
							user.lock().unwrap().update_group(gid, None);
							if gid == group_with.lock().unwrap().id {
								*group_with.lock().unwrap() = GroupRef::default();
								*group_member.lock().unwrap() = GroupMember::default();
							}
						}
						wake.wake();
					}
					NPushStream::RemoveUnitFromGroup(remove_unit, gid, _remover) => {
						let uid = user.lock().unwrap().uid;
						let now_chat = group_with.lock().unwrap().id;
						if remove_unit == uid {
							record.lock().unwrap().remove_group(gid);
							user.lock().unwrap().remove_group(gid);
							if now_chat == gid {
								*group_with.lock().unwrap() = GroupRef::default();
								*group_member.lock().unwrap() = GroupMember::default();
							}
						} else {
							Self::update_group(&mut req, group_with.clone(), group_member.clone(), gid, user.clone());
						}
						wake.wake();
					}
					NPushStream::IntoGroupReq(uid, group_ref) => {
						if let Some(user_ref) = get_user_ref(&mut req, uid) {
							wait_list.lock().unwrap().add_request(RequestType::IntoGroup(group_ref, user_ref));
							wake.wake();
						}
					}
				}
			}

		});
	}
	fn update_group(req: &mut TcpStream, group_with: Arc<Mutex<GroupRef>>, group_member: Arc<Mutex<GroupMember>>, gid: GroupId, user: Arc<Mutex<UserInfo>>) {
		if let Some(gf) = get_group_ref(req, gid) {
			user.lock().unwrap().update_group(gid, Some(gf.clone()));
			if group_with.lock().unwrap().id == gid {
				*group_with.lock().unwrap() = gf;
				
			}
		}
		let is_eq =  gid == group_member.lock().unwrap().id;
		if is_eq {
			if let Some(gm) = get_group_member(req, gid) {
				*group_member.lock().unwrap() = gm;
			}
		}
	}
	pub fn ui(&mut self, ui: &mut cpui::Ui<'_>) {
		if self.sub_view == MainViewSubView::Chat {
			let chat_with_uid = self.chat_view.chat_with.lock().unwrap().uid;
			if chat_with_uid != 0 {
				self.record.lock().unwrap().clear_chat_notice(chat_with_uid);
			}
		}
		if self.sub_view == MainViewSubView::Group {
			let chat_with_gid = self.group_view.chat_with.lock().unwrap().id;
			if chat_with_gid != 0 {
				self.record.lock().unwrap().clear_group_notice(chat_with_gid);
			}
		}
		if !self.sync_thread {
			match get_accent() {
				Some(c) => self.def_accent = c,
				None => self.def_accent = ui.theme().accent
			}
			Self::sync(ui, self.req.try_clone().unwrap(), self.push.take().unwrap(), self.user.clone(), self.req_wait_list.clone(), self.record.clone(), self.chat_view.user_msg_down.clone(), self.chat_view.chat_with.clone(), self.group_view.chat_with.clone(), self.group_view.member.clone(), self.group_view.user_msg_down.clone());
			self.sync_thread = true;
			let record_c = self.record.clone();
			let req_wait_list_c = self.req_wait_list.clone();
			let save_time_c = self.save_time.clone();
			let uid = self.user.lock().unwrap().uid;
			let save_error_c = self.save_error_msg.clone();
			let theme_c = self.custom_theme.clone();
			thread::spawn(move || {
				let ins = *save_time_c.lock().unwrap();
				loop {
					if let Err(e) = save_data(uid, &*record_c.lock().unwrap(), &*req_wait_list_c.lock().unwrap(), &*save_time_c.lock().unwrap(), &*theme_c.lock().unwrap()) {
						save_error_c.lock().unwrap().show_without_ui("用户数据保存失败".to_string(), format_args!("{e}").to_string());
					}
					sleep(ins);
				}
			});
		}
		let theme_mode = &self.custom_theme.lock().unwrap().mode.clone();
		let theme_accent = &self.custom_theme.lock().unwrap().accent.clone();
		match theme_mode {
			ThemeMode::Auto => {
				let accent = {
					if let Some(c) = theme_accent {
						c.to_color()
					} else {
						self.def_accent
					}
				};
				let ltheme = Theme::light().with_accent(accent);
				let dtheme = Theme::dark().with_accent(accent);
				ui.set_themes(
					ltheme,
					dtheme
				);
			}
			ThemeMode::Light => {
				if let Some(c) = theme_accent {
					ui.set_theme(Theme::light().with_accent(c.to_color()));
				} else {
					ui.set_theme(Theme::light().with_accent(self.def_accent));
				}
			}
			ThemeMode::Dark => {
				if let Some(c) = theme_accent {
					ui.set_theme(Theme::dark().with_accent(c.to_color()));
				} else {
					ui.set_theme(Theme::dark().with_accent(self.def_accent));
				}
			}
		}
		let palette = if ui.theme().is_dark() {
			self.profile_color_dark.clone()
		} else {
			self.profile_color.clone()
		};
		ui.row().fill().children(|ui| {
			ui.column().w(120).h_fill().p(4).gap(4).bordered().rounded_tr_md().rounded_br_md().children(|ui| {
				ui.sidebar_label("R3Client");
				ui.stack().w_fill().children(|ui| {
					ui.sidebar_item(&mut self.sub_view, MainViewSubView::Chat, "聊天").icon(IconName::MessageCircle);
					let count = self.record.lock().unwrap().get_chat_notice_sum_count();
					notice_badge_stack(ui, count);
				});
				ui.stack().w_fill().children(|ui| {
					let count = self.record.lock().unwrap().get_group_notice_sum_count();
					ui.sidebar_item(&mut self.sub_view, MainViewSubView::Group, "群组").icon(IconName::Users);
					notice_badge_stack(ui, count);
				});
				ui.sidebar_item(&mut self.sub_view, MainViewSubView::Find, "搜索").icon(IconName::Search);
				ui.stack().w_fill().children(|ui| {
					ui.sidebar_item(&mut self.sub_view, MainViewSubView::Request, "请求").icon(IconName::GitPullRequest);
					let count = self.req_wait_list.lock().unwrap().get_len();
					notice_badge_stack(ui, count);
				});
				ui.sidebar_item(&mut self.sub_view, MainViewSubView::Setting, "设置").icon(IconName::Settings);
				ui.spacer();
				ui.row().gap(4).children(|ui| {
					// let user = self.user.lock().unwrap();
					let color = avatar_color(&*self.user.lock().unwrap(), &palette);
					// let name = &user.name.clone();
					let fcolor = ui.theme().foreground;
					ui.avatar(&self.user.lock().unwrap().name).bg(color).text_color(fcolor);
					avatar_name(ui, &self.user.lock().unwrap().name);
				});
			});
			match &self.sub_view {
				MainViewSubView::Chat => {
					*self.chat_view.user_msg_down.lock().unwrap() = true;
					let msg = self.chat_view.ui(ui, &*self.user.lock().unwrap(), &*self.record.lock().unwrap(),&palette);
					self.action_exec(msg);
				}
				MainViewSubView::Group => {
					*self.group_view.user_msg_down.lock().unwrap() = true;
					let msg = self.group_view.ui(ui, &*self.user.lock().unwrap(), &*self.record.lock().unwrap(), &palette);
					self.action_exec(msg);
				}
				MainViewSubView::Find => {
					let msg = self.search_view.ui(ui, &self.user.lock().unwrap(), &palette);
					self.action_exec(msg);
				},
				MainViewSubView::Request => {
					let msg = self.request_view.ui(ui, &*self.req_wait_list.lock().unwrap(), &palette);
					self.action_exec(msg);
				},
				MainViewSubView::Setting => {
					self.setting_view.ui(ui, self.save_time.clone(), self.custom_theme.clone());
				}
			}
		});
		self.save_error_msg.lock().unwrap().definition_without_ui(ui);
		// ui.title(format_args!("Hello! {}", self.user.name));
	}
	fn action_exec(&mut self, msg: ActionR3) {
		match msg {
			ActionR3::AddFriend(uid) => {
				send(&mut self.req, NReq::Single(NReqSigle::AddFriendReq(uid)));
			}
			ActionR3::DismissFriend(uid) => {
				if let Some(user_ref) = get_user_ref(&mut self.req, uid) {
					self.req_wait_list.lock().unwrap().remove_request(RequestType::Friend(user_ref, String::new()));
				}
			}
			ActionR3::SureFriend(uid, token) => {
				if let Some(user_ref) = get_user_ref(&mut self.req, uid) {
					self.user.lock().unwrap().add_friend(user_ref.clone());
					self.req_wait_list.lock().unwrap().remove_request(RequestType::Friend(user_ref, String::new()));
					send(&mut self.req, NReq::Single(NReqSigle::SureFriendReq(uid, token)));
				}
			}
			ActionR3::Send(t, m) => {
				if let TargetAddress::User(uid) = t {
					self.record.lock().unwrap().push_message(uid, m.clone());
					if self.chat_view.chat_with.lock().unwrap().uid == uid {
						*self.chat_view.user_msg_down.lock().unwrap() = true;
					}
				}
				if let TargetAddress::Group(g) = t {
					if self.group_view.chat_with.lock().unwrap().id == g {
						*self.group_view.user_msg_down.lock().unwrap() = true;
					}
				}
				send(&mut self.req, NReq::Single(NReqSigle::Send(t, m)));
			}
			ActionR3::ChatWith(user_ref) => {
				*self.chat_view.user_msg_down.lock().unwrap() = true;
				*self.chat_view.chat_with.lock().unwrap() = user_ref;
				self.sub_view = MainViewSubView::Chat;
			}
			ActionR3::RemoveFriend(uid) => {
				self.user.lock().unwrap().remove_friend_uid(uid);
				send(&mut self.req, NReq::Single(NReqSigle::RemoveFriend(uid)));
				if self.chat_view.chat_with.lock().unwrap().uid == uid {
					*self.chat_view.chat_with.lock().unwrap() = UserRef::default();
					self.record.lock().unwrap().remove_chat(uid);
				}
			}
			ActionR3::CreateGroup(name) => {
				let ret = send_receive(&mut self.req, NReq::CreateGroup(name));
				let ret: NReturnReq = serde_json::from_str(&ret).unwrap();
				if let NReturnReq::CreateGroup(group_ref) = ret {
					self.user.lock().unwrap().add_group(group_ref);
				}
			}
			ActionR3::GetGroupMemberToGroupView(gid) => {
				let ret = send_receive(&mut self.req, NReq::GetGroupMember(gid));
				let ret: NReturnReq = serde_json::from_str(&ret).unwrap();
				if let NReturnReq::GetGroupMember(member) = ret {
					if member.is_some() {
						*self.group_view.member.lock().unwrap() = member.unwrap();
					}
				}
			}
			ActionR3::InviteGroup(gid, user_ref_vec) => {
				for user_ref in user_ref_vec {
					send(&mut self.req, NReq::Single(NReqSigle::InviteGroupReq(user_ref.uid, gid)));
				}
			}
			ActionR3::SearchUserToSearchView(uid) => {
				let user_ref_opt = get_user_ref(&mut self.req, uid);
				self.search_view.take_user(user_ref_opt);
			}
			ActionR3::DismissInviteGroup(g, user_ref) => {
				self.req_wait_list.lock().unwrap().remove_request(RequestType::Group(g, user_ref, String::new()));
			}
			ActionR3::SureGroup(g, token) => {
				self.user.lock().unwrap().add_group(g.clone());
				self.req_wait_list.lock().unwrap().remove_request(RequestType::Group(g.clone(), UserRef::default(), String::new()));
				send(&mut self.req, NReq::Single(NReqSigle::SureGroupReq(g.id, token)));
			}
			ActionR3::GroupChangePermission(gid, uid, per) => {
				send(&mut self.req, NReq::Single(NReqSigle::SetGroupUnitPermission(gid, uid, per)));
			}
			ActionR3::DismissGroup(gid) => {
				self.record.lock().unwrap().remove_group(gid);
				send(&mut self.req, NReq::Single(NReqSigle::DisbandGroup(gid)));
			}
			ActionR3::RemoveUnitFromGroup(gid, uid) => {
				if uid == self.user.lock().unwrap().uid {
					self.record.lock().unwrap().remove_group(gid);
					send(&mut self.req, NReq::Single(NReqSigle::RemoveSelfFromGroup(gid)));
				} else {
					send(&mut self.req, NReq::Single(NReqSigle::RemoveUnitFromGroup(uid, gid)));
				}
			}
			ActionR3::SwitchChatWith(uid) => {
				if is_friend(&*self.user.lock().unwrap(), uid) == IsFriend::Yes {
					if let Some(user_ref) = get_user_ref(&mut self.req, uid) {
						*self.chat_view.chat_with.lock().unwrap() = user_ref;
						*self.chat_view.user_msg_down.lock().unwrap() = true;
						self.sub_view = MainViewSubView::Chat;
					}
				}
			}
			ActionR3::IntoGroup(gid) => {
				send(&mut self.req, NReq::Single(NReqSigle::IntoGroupReq(gid)));
			}
			ActionR3::SwitchGroupWith(gid) => {
				if let Some(group_ref) = get_group_ref(&mut self.req, gid) {
					*self.group_view.chat_with.lock().unwrap() = group_ref;
					*self.group_view.user_msg_down.lock().unwrap() = true;
					self.sub_view = MainViewSubView::Group;
				}
			}
			ActionR3::SureIntoGroup(user_ref, group_ref) => {
				send(&mut self.req, NReq::Single(NReqSigle::SureIntoGroupReq(user_ref.uid, group_ref.id)));
				self.req_wait_list.lock().unwrap().remove_request(RequestType::IntoGroup(group_ref, user_ref));
			}
			ActionR3::SearchGroupToSearchView(gid) => {
				let group_ref_opt = get_group_ref(&mut self.req, gid);
				self.search_view.take_group(group_ref_opt);
			}
			ActionR3::DismissIntoGroup(user_ref, group_ref) => {
				self.req_wait_list.lock().unwrap().remove_request(RequestType::IntoGroup(group_ref, user_ref));
			}
			ActionR3::None => {}
		}
	}
}