use std::error::Error;
use std::fmt::{Debug, Display, Formatter, format};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
// use std::sync::s
use serde::{Deserialize, Serialize};

pub type GroupId = u64;
pub type UserId = u64;

#[derive(Debug, Deserialize, Serialize, Clone, PartialEq, Eq)]
pub struct GroupUserAddress {
    gid: GroupId, 
    uid: UserId
}

impl GroupUserAddress {
    pub fn to_string(gid: GroupId, uid: UserId) -> String {
        format!("{}-{}", gid, uid)
    }
    pub fn to_tag(&self) -> String {
        format!("{}-{}", self.gid, self.uid)
    }
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct UserFriendReq {
    pub a: UserId,
    pub b: UserId,
    pub token: String
}

impl Default for UserFriendReq {
    fn default() -> Self {
        Self {
            a: 0,
            b: 0,
            token: String::new()
        }
    }
}

impl Eq for UserFriendReq {}

impl PartialEq for UserFriendReq {
    fn eq(&self, other: &Self) -> bool {
        (self.a == other.a && self.b == other.b) || (self.a == other.b && self.b == other.a)
    }
}

#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
pub enum TargetAddress {
    User(UserId),
    Group(GroupId)
}
#[derive(Deserialize, Serialize, Debug, Clone)]
pub enum FromAddress {
    User(UserId),
    Group(GroupId, UserId)
}

#[derive(Deserialize, Serialize, Debug)]
pub enum NPushStream {
    Send(FromAddress, ChatMessage),
    AddFriendReq(UserId, String),
    SureFriendReq(UserId),
    InviteGroupReq(UserId, GroupRef, String),
    SureGroupReq(UserId, GroupId),
    RemoveUnitFromGroup(UserId, GroupId, UserId),
    UpdateGroup(GroupId, Option<GroupHeader>),
    RemoveFriend(UserId),
    IntoGroupReq(UserId, GroupRef)
}

#[derive(Deserialize, Serialize, Debug)]
pub enum NReqSigle {
    Send(TargetAddress, ChatMessage),
    AddFriendReq(UserId),
    SureFriendReq(UserId, String),
    InviteGroupReq(UserId, GroupId),
    SureGroupReq(GroupId, String),
    RemoveUnitFromGroup(UserId, GroupId),
    SetGroupUnitPermission(GroupId, UserId, GroupPermission),
    DisbandGroup(GroupId),
    RemoveSelfFromGroup(GroupId),
    RemoveFriend(UserId),
    IntoGroupReq(GroupId),
    SureIntoGroupReq(UserId, GroupId)
}

#[derive(Deserialize, Serialize, Debug)]
pub enum NReq {
    GetUserFromUid(UserId),
    Single(NReqSigle),
    CreateGroup(String),
    GetGroupFromId(GroupId),
    GetGroupRefFromId(GroupId),
    GetGroupMember(GroupId)
}


#[derive(Deserialize, Serialize)]
pub enum NReturnReq {
    GetUserFromUid(Option<UserRef>),
    CreateGroup(GroupRef),
    GetGroupFromId(Option<GroupHeader>),
    GetGroupRefFromId(Option<GroupRef>),
    GetGroupMember(Option<GroupMember>)
}

#[derive(Debug, Deserialize, Serialize)]
pub struct GroupMember {
    pub id: GroupId,
    pub member: Vec<GroupUnit>
}

impl Default for GroupMember {
    fn default() -> Self {
        Self {
            id: 0,
            member: Vec::new()
        }
    }
}

impl GroupMember {
    pub fn new() -> Self {
        Self {
            id: 0,
            member: Vec::new()
        }
    }
}

pub trait MiniUser {
    fn get_friend(&self) -> Vec<UserId>;
    fn get_uid(&self) -> UserId;
    fn get_ref(&self) -> UserRef;
    fn get_name(&self) -> String;
}

#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct UserInfo {
    pub uid: UserId,
    pub name: String,
    pub friend: Vec<UserRef>,
    pub password: String,
    pub group: Vec<GroupRef>
}

impl UserInfo {
    pub fn add_friend(&mut self, user_ref: UserRef) {
        if !self.friend.contains(&user_ref) {
            self.friend.push(user_ref);
        }
    }
    pub fn remove_friend_uid(&mut self, uid: UserId) {
        if let Some(idx) = self.friend.iter().position(|x| x.uid == uid) {
            self.friend.remove(idx);
        }
    }
    pub fn remove_friend(&mut self, user_ref: UserRef) {
        if let Some(idx) = self.friend.iter().position(|x| *x == user_ref) {
            self.friend.remove(idx);
        }
    }
    pub fn get_friend(&self) -> Vec<UserRef> {
        self.friend.clone()
    }
    pub fn to_ref(&self) -> UserRef {
        UserRef {
            name: self.name.clone(),
            uid: self.uid,
            friend: self.friend.clone().into_iter().map(|x| x.uid).collect()
        }
    }
    pub fn get_group(&self) -> Vec<GroupRef> {
        self.group.clone()
    }
    pub fn add_group(&mut self, group_ref: GroupRef) {
        if let None = self.group.iter().find(|x| x.id == group_ref.id) {
            self.group.push(group_ref);
        }
    }
    pub fn remove_group(&mut self, gid: GroupId) {
        println!("remove: {gid}");
        if let Some(idx) = self.group.iter().position(|x| x.id == gid) {
            self.group.remove(idx);
        }
    }
    pub fn get_mut_group(&mut self, gid: GroupId) -> Option<&mut GroupRef> {
        if let Some(g) = self.group.iter_mut().find(|x| x.id == gid) {
            Some(g)
        } else {
            None
        }
    }
    pub fn remove_unit_from_group(&mut self, group: GroupId, unit: UserId) {
        if let Some(g) = self.get_mut_group(group) {
            let idx = g.user.iter().position(|x| *x == unit);
            if idx.is_some() {
                g.user.remove(idx.unwrap());
            }
        }
    }
    pub fn update_group(&mut self, gid: GroupId, group_ref: Option<GroupRef>) {
        if let Some(group_ref) = group_ref {
            if let Some(idx) = self.group.iter().position(|x| x.id == group_ref.id) {
                self.remove_group(group_ref.id);
                self.group.insert(idx, group_ref);
            }
        } else {
            self.remove_group(gid);
        }
    }
    pub fn exist_group(&self, gid: GroupId) -> bool {
        self.group.iter().find(|x| x.id == gid).is_some()
    }
}

impl MiniUser for UserInfo {
    fn get_friend(&self) -> Vec<UserId> {
        self.friend.clone().into_iter().map(|x| x.uid).collect()
    }
    fn get_uid(&self) -> UserId {
        self.uid
    }
    fn get_ref(&self) -> UserRef {
        self.to_ref()
    }
    fn get_name(&self) -> String {
        self.name.clone()
    }
}

impl Default for UserInfo {
    fn default() -> Self {
        Self { uid: 0, name: "".to_string(), friend: Vec::new(), password: "".to_string(), group: Vec::new() }
    }
}

#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct UserRef {
    pub uid: UserId,
    pub name: String,
    pub friend: Vec<UserId>
}

impl Default for UserRef {
    fn default() -> Self {
        Self { uid: 0, name: "".to_string(), friend: Vec::new() }
    }
}

impl PartialEq for UserRef {
    fn eq(&self, other: &Self) -> bool {
        self.uid == other.uid
    }
}
impl Eq for UserRef {}
impl MiniUser for UserRef {
    fn get_friend(&self) -> Vec<UserId> {
        self.friend.clone()
    }
    fn get_uid(&self) -> UserId {
        self.uid
    }
    fn get_ref(&self) -> UserRef {
        self.clone()
    }
    fn get_name(&self) -> String {
        self.name.clone()
    }
}

#[derive(PartialEq, Eq)]
pub enum IsFriend {
    Yes,
    No,
    Eq
}

pub fn is_friend(user: &impl MiniUser, other: UserId) -> IsFriend {
    if user.get_uid() == other {
        return IsFriend::Eq
    }
    for i in &user.get_friend() {
        if *i == other {
            return IsFriend::Yes;
        }
    }
    IsFriend::No
}

impl PartialEq for UserInfo {
    fn eq(&self, other: &Self) -> bool {
        self.uid == other.uid
    }
}

pub fn get_user_ref(req: &mut TcpStream, uid: UserId) -> Option<UserRef> {
    let ret = send_receive(req, NReq::GetUserFromUid(uid));
    let ret:NReturnReq = serde_json::from_str(ret.as_str()).unwrap();
    if let NReturnReq::GetUserFromUid(ur) = ret {
        if let Some(retu) = ur {
            return Some(retu);
        }
    }
    None
}

pub fn get_group_ref(req: &mut TcpStream, gid: GroupId) -> Option<GroupRef> {
    let ret = send_receive(req, NReq::GetGroupRefFromId(gid));
    let ret:NReturnReq = serde_json::from_str(ret.as_str()).unwrap();
    if let NReturnReq::GetGroupRefFromId(ur) = ret {
        if let Some(retu) = ur {
            return Some(retu);
        }
    }
    None
}
pub fn get_group_member(req: &mut TcpStream, gid: GroupId) -> Option<GroupMember> {
    let ret = send_receive(req, NReq::GetGroupMember(gid));
    let ret:NReturnReq = serde_json::from_str(ret.as_str()).unwrap();
    if let NReturnReq::GetGroupMember(ur) = ret {
        if let Some(retu) = ur {
            return Some(retu);
        }
    }
    None
}

#[derive(Debug, Deserialize, Serialize, Clone, PartialEq, Eq, PartialOrd)]
pub enum GroupPermission {
    Chat,
    Administrator,
    All
}

impl GroupPermission {
    pub fn is_chat(&self) -> bool {
        self == &GroupPermission::Chat
    }
    pub fn is_admin(&self) -> bool {
        self == &GroupPermission::Administrator
    }
    pub fn is_all(&self) -> bool {
        self == &GroupPermission::All
    }
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct GroupHeader {
    pub id: GroupId,
    pub name: String,
    pub user: Vec<GroupUnit>
}

impl Default for GroupHeader {
    fn default() -> Self {
        GroupHeader { id: 0, name: String::new(), user: Vec::new() }
    }
}

impl GroupHeader {
    pub fn to_ref(&self) -> GroupRef {
        GroupRef {
            name: self.name.clone(),
            id: self.id.clone(),
            user: self.user.iter().map(|x| x.user.uid).collect(),
            boss: self.get_boss()
        }
    }
    pub fn find_user_unit(&self, uid: UserId) -> Option<GroupUnit> {
        if let Some(u) = self.user.iter().find(|x| x.user.uid == uid) {
            return Some(u.clone())
        }
        None
    }
    pub fn remov_unit(&mut self, uid: UserId) {
        if let Some(idx) = self.user.iter().position(|x| x.user.uid == uid) {
            self.user.remove(idx);
        }
    }
    pub fn get_boss(&self) -> UserId {
        self.user.iter().find(|x| x.permission == GroupPermission::All).unwrap().user.uid
    }
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct GroupUnit {
    pub user: UserRef,
    pub permission: GroupPermission
}

impl GroupUnit {
    pub fn new(user: UserRef) -> Self {
        Self {
            user,
            permission: GroupPermission::Chat
        }
    }
}

#[derive(Deserialize, Serialize, Clone, Debug, PartialEq, PartialOrd)]
pub struct GroupRef {
    pub boss: UserId,
    pub name: String,
    pub id: GroupId,
    pub user: Vec<UserId>
}

impl Default for GroupRef {
    fn default() -> Self {
        Self { name: String::new(), id: 0, user: Vec::new(), boss: 0 }
    }
}

#[derive(Debug, Deserialize, Serialize)]
pub enum UserError {
    InvalidUID,
    NotFoundUser
}

impl Display for UserError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            UserError::InvalidUID => write!(f, "非法UID"),
            UserError::NotFoundUser => write!(f, "未找到指定的用户")
        }
    }
}

impl Error for UserError {}


#[derive(Deserialize, Serialize, Debug)]
pub struct LoginRequest {
    pub uid: UserId,
    pub password: String,
    pub name: String,
    pub state: LoginReqState
}

#[derive(Deserialize, Serialize, Debug)]
pub enum LoginReqState {
    SignUp,
    Login,
    ConversionBoost,
    ConversionSendStream(String)
}

#[derive(Deserialize, Serialize, Debug)]
pub enum ReturnNLoginReq {
    OK(UserInfo, String),
    UserNotFound,
    PasswordError,
    UserCreateOK(UserId),
    ConversionBoostSuccessful,
    ConversionSendStreamSuccessful,
    ConversionBoostFail,
    ConversionSendStreamFail
}

#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
pub struct ChatMessage {
	pub sender: UserRef,
	pub message: String
}

impl Default for ChatMessage {
	fn default() -> Self {
		Self { sender: UserRef::default(), message: String::new() }
	}
}

impl Display for ChatMessage {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		write!(f, "{}: {}", self.sender.name, self.message)
	}
}

pub fn send_receive<'a, S: Deserialize<'a> + Serialize + Debug>(tcp: &mut TcpStream, send_msg: S) -> String {
    dbg!(&send_msg);
    send(tcp, send_msg);
    receive(tcp)
}

pub fn send<'a, S: Deserialize<'a> + Serialize>(tcp: &mut TcpStream, send_msg: S) {
    let msg = format!("{}\n", serde_json::to_string(&send_msg).unwrap());
    tcp.write_all(msg.as_bytes()).unwrap();
}

pub fn receive(tcp: &TcpStream) -> String {
    let mut ret = String::new();
    match BufReader::new(tcp).read_line(&mut ret) {
        Ok(0) => return "OVER".to_string(),
        Err(_) => return "OVER".to_string(),
        _ => ()
    }
    println!("{ret}");
    ret
}