use Message::{ChatMessage, GroupId, GroupPermission, GroupRef, GroupUnit, IsFriend, MiniUser, UserId, UserRef, is_friend};
use iced::widget::{self, row};
use crate::state::{RMessage::{self, UserCard}, UXD};
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub enum MUserCard {
    ChatWith(UserRef),
    AddFriend(UserId),
    SureFriend(UserRef),
    ReqFriendNone(UserRef),
    ReqIntoGroupNone(UserRef),
    SureGroup(GroupRef),
	RemoveUnitFromGroup(UserId, GroupId),
	SetGroupUnitAdministrator(GroupId, UserId, bool)
}

fn is_friend_opt<T: MiniUser>(user: T, friend: UserRef) -> widget::Container<'static, RMessage> {
	let uid = user.get_uid();
	let opt = match is_friend(&user, friend.uid) {
		IsFriend::Yes => {
			widget::container(widget::button("聊天").on_press(RMessage::UserCard(MUserCard::ChatWith(user.get_ref()))))
		}
		IsFriend::No => {
			widget::container(widget::button("添加好友").on_press(RMessage::UserCard(MUserCard::AddFriend(uid))))
		}
		IsFriend::Eq => {
			widget::container(widget::space())
		}
	};
	opt
}

pub fn user_card<T: MiniUser + Clone>(user: T, friend: UserRef, uxd: &UXD) -> iced::Element<'_, RMessage> {
    let opt = is_friend_opt(user.clone(), friend);
    widget::container(
widget::row![
            widget::column![
                widget::text(user.get_name()).size(uxd.subtile_font_size),
                widget::text(format!("UID: {}", user.get_uid())),
                ].spacing(uxd.content_space).padding(uxd.view_padding),
            widget::container(opt).padding(uxd.view_padding).width(iced::Fill).align_x(iced::Right)
            ].align_y(iced::Center),
        ).width(iced::Fill).style(widget::container::rounded_box).into()
}

pub fn user_friend_req(user: UserRef, uxd: &UXD) -> iced::Element<'_, RMessage> {
    let userf = user.clone();
    widget::container(
widget::row![
            widget::column![
                widget::text(user.name).size(uxd.subtile_font_size),
                widget::text(format!("UID: {}", user.uid)),
                ].spacing(uxd.content_space).padding(uxd.view_padding),
            widget::container(
                widget::row![
                    widget::button("同意").on_press(RMessage::UserCard(MUserCard::SureFriend(userf.clone()))),
                    widget::button("拒绝").style(widget::button::danger).on_press(UserCard(MUserCard::ReqFriendNone(userf)))
                ].spacing(uxd.content_space)
            ).padding(uxd.view_padding).width(iced::Fill).align_x(iced::Right)
            ].align_y(iced::Center),
        ).width(iced::Fill).style(widget::container::rounded_box).into()
}

pub fn user_into_group_req(user: UserRef, gr: GroupRef, uxd: &UXD) -> iced::Element<'_, RMessage> {
    let userf = user.clone();
    widget::container(
widget::row![
            widget::column![
                widget::text(format!("{}-邀请你加入群聊{}", user.name, gr.name)).size(uxd.subtile_font_size),
                widget::text(format!("GID: {}", gr.id)),
                ].spacing(uxd.content_space).padding(uxd.view_padding),
            widget::container(
                widget::row![
                    widget::button("同意").on_press(RMessage::UserCard(MUserCard::SureGroup(gr.clone()))),
                    widget::button("拒绝").style(widget::button::danger).on_press(UserCard(MUserCard::ReqIntoGroupNone(userf)))
                ].spacing(uxd.content_space)
            ).padding(uxd.view_padding).width(iced::Fill).align_x(iced::Right)
            ].align_y(iced::Center),
        ).width(iced::Fill).style(widget::container::rounded_box).into()
}

pub fn user_group_card(group_id: GroupId, per: GroupPermission, unit: GroupUnit, me: UserRef, uxd: &UXD) -> iced::Element<'_, RMessage> {
	let moveout = widget::button("踢出").style(widget::button::danger).on_press(RMessage::UserCard(MUserCard::RemoveUnitFromGroup(unit.user.uid, group_id)));
	let opt = is_friend_opt(unit.user.clone(), me.clone());
	let perw = match per {
		GroupPermission::All => {
			widget::container(widget::column![
				widget::toggler(unit.permission==GroupPermission::Administrator).label("管理员").on_toggle(move |x| RMessage::UserCard(MUserCard::SetGroupUnitAdministrator(group_id, unit.user.uid, x))),
				moveout
				].align_x(iced::Center))
		}
		GroupPermission::Administrator => {
			if unit.permission == GroupPermission::All {
				widget::container(
				widget::space()
				)
			} else {
				widget::container(
				widget::column![
					moveout
					].align_x(iced::Right)
				)
			}
			
		}
		GroupPermission::Chat => {
			widget::container(widget::column![
				widget::space()
				])
		}
	};
	let z = if unit.user.uid == me.uid {
		widget::container(widget::space())
	} else {
		widget::container(perw)
	};
    widget::container(
widget::row![
			widget::column![
				widget::text(unit.user.name).size(uxd.subtile_font_size),
				widget::text(format!("UID: {}", unit.user.uid)),
				].spacing(uxd.content_space).padding(uxd.view_padding),
			widget::container(
				row(
					[
						widget::container(opt).into(),
						widget::container(z).into()
					]
				).spacing(uxd.content_space)
			)
		].spacing(uxd.content_space).align_y(iced::Center),
	).width(iced::Fill).style(widget::container::rounded_box).into()
}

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
}

pub fn chat_text(msg: ChatMessage, me: bool, uxd: &UXD) -> iced::Element<'static, RMessage> {
	let c = widget::container(
		widget::text(msg.message)
	).style(move |x: &iced::Theme| me.then(||widget::container::primary(x)).unwrap_or_else(|| widget::container::bordered_box(x)))
	.padding(uxd.view_padding)
	.width(iced::Shrink);
	if me {
		return widget::column(
			[
				widget::text(msg.sender.name.clone()).align_x(iced::Right).style(widget::text::secondary).into(),
				widget::container(c).width(iced::Fill).align_x(iced::Right).into()
			]
		).align_x(iced::Right).into()
	}
	widget::column(
		[
			widget::text(msg.sender.name.clone()).align_x(iced::Left).style(widget::text::secondary).into(),
			widget::container(c).width(iced::Fill).align_x(iced::Left).into()
		]
	).into()
}