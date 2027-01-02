use std::collections::HashMap;
use std::net::TcpStream;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{mpsc, Mutex, Arc};
use std::thread::{self, sleep};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use Message::{ChatMessage, FromAddress, GroupHeader, GroupId, GroupMember, GroupPermission, GroupRef, GroupUserAddress, NPushStream, NReq, NReqSigle, NReturnReq, TargetAddress, UserFriendReq, UserId, receive, send};
use crate::config::{RIMSConfig, save_data};
use crate::connect_instance::PushCIMessage::SystemReq;
use crate::user::UserManagement;

#[derive(Debug, Serialize, Deserialize, Default, Clone)]
pub struct OfflineMessagePool {
    pool: HashMap<u64, Vec<CIMessage>>
}

impl OfflineMessagePool {
    pub fn add_message(&mut self, uid: u64, msg: CIMessage) {
        if let Some(x) = self.pool.get_mut(&uid) {
            x.push(msg);
            return;
        }
        self.pool.insert(uid, vec![msg]);
    }
    pub fn get_message(&mut self, uid: u64) -> Option<Vec<CIMessage>> {
        if let Some(x) = self.pool.remove(&uid) {
            return Some(x)
        }
        None
    }
}

#[derive(Debug)]
pub struct OnlinePool {
    pool: HashMap<u64, ConnectBall>,
    usm: Arc<Mutex<UserManagement>>,
    ssender: Sender<CIMessage>,
    srevc: Receiver<CIMessage>,
    pub offline_pool: Arc<Mutex<OfflineMessagePool>>
}

impl OnlinePool {
    pub fn new(usm: Arc<Mutex<UserManagement>>, oflp: Arc<Mutex<OfflineMessagePool>>, cfg: &RIMSConfig) -> Self {
        let usm_c = usm.clone();
        let oflp_c = oflp.clone();
        let cfg_c = cfg.clone();
        thread::spawn(move || {
            loop {
                sleep(cfg_c.save_time);
                let usm = usm_c.lock().unwrap().clone();
                let oflp = oflp_c.lock().unwrap().clone();
                match save_data(usm, oflp) {
                    Ok(_) => println!("定时保存成功"),
                    Err(e) => println!("配置保存失败: {e}")
                }
            }
        });
        let (bsender, brecv) = mpsc::channel();
        Self {
            pool: HashMap::new(),
            usm,
            ssender: bsender,
            srevc: brecv,
            offline_pool: oflp
        }
    }
    pub fn find_instance(&self, uid: u64) -> Option<&ConnectBall> {
        self.pool.get(&uid)
    }
    pub fn find_mut_instance(&mut self, uid: u64) -> Option<&mut ConnectBall> {
        self.pool.get_mut(&uid)
    }
    pub fn add_instance(&mut self, push: TcpStream, req: TcpStream, uid: u64) {
        let (ssender, srecv) = mpsc::channel();
        let ci = Arc::new(Mutex::new(ConnectInstance {
            uid: uid,
            push_stream: Some(push),
            req_stream: Some(req),
            usm: self.usm.clone(),
            sender: self.ssender.clone(),
            recv: Arc::new(Mutex::new(srecv))
        }));
        let mut cb = ConnectBall {
            instance: ci.clone(),
            send: ssender,
            willremove: false
        };
        if let Some(m) = self.offline_pool.lock().unwrap().get_message(uid) {
            cb.run(m);
        } else {
            cb.run(vec![]);
        }
        self.pool.insert(uid, cb);
        println!("用户{uid},成功升入在线池!");
    }
    fn send_push_msg(&mut self, uid: u64, msg: CIMessage) {
        if let Some(i) = self.find_instance(uid) {
            i.send.send(msg).unwrap();
        } else {
            println!("消息: {msg:?} 进入离线池");
            self.offline_pool.lock().unwrap().add_message(uid, msg);
        }
    }
    fn group_send(&mut self, gid: GroupId, msg: CIMessage) {
        let users = self.usm.lock().unwrap().get_group_member(gid).unwrap_or_else(|| vec![]);
        self.useres_send(users, msg);
    }
    fn useres_send(&mut self, users: Vec<u64>, msg: CIMessage) {
        for u in users {
            self.send_push_msg(u, msg.clone());
        }
    }
    pub fn message_stream(&mut self) {
        while let Ok(m) = self.srevc.try_recv() {
            match m {
                CIMessage::Close(u) => {
                    if let Some(i) = self.find_mut_instance(u) {
                        i.send.send(CIMessage::Push(SystemReq(PushCISystemReq::Close))).unwrap();
                        i.willremove = true;
                    }
                }
                CIMessage::Push(x) => match x {
                    PushCIMessage::SystemReq(x) => match x {
                        PushCISystemReq::ACK(u) => {
                            if let Some(i) = self.find_mut_instance(u) {
                                if i.willremove {
                                    self.pool.remove(&u);
                                    println!("在线池id-{u}已被消毁!");
                                }
                            }
                        }
                        _ => ()
                    }
                    _ => ()
                }
                CIMessage::Req(x) => match x {
                    ReqCIMessage::Send(s, t, c) => {
                        match t {
                            TargetAddress::User(u) => {
                                self.send_push_msg(u, CIMessage::Push(PushCIMessage::Send(FromAddress::User(s), c)))
                            }
                            TargetAddress::Group(g) => {
                                let ret = self.usm.lock().unwrap().get_group_member(g);
                                if let Some(v) = ret {
                                    for i in v {
                                        self.send_push_msg(i, CIMessage::Push(PushCIMessage::Send(FromAddress::Group(g, s), c.clone())));
                                    }
                                }
                            }
                        }
                    }
                    ReqCIMessage::ReqAddFriend(sender, target, token) => {
                        self.send_push_msg(target, CIMessage::Push(PushCIMessage::ReqAddFriend(sender, token)));
                    }
                    ReqCIMessage::ReqSureFriend(s, t) => {
                        self.send_push_msg(t, CIMessage::Push(PushCIMessage::ReqSureFriend(s)));
                    }
                    ReqCIMessage::ReqInviteGroup(s, t, gr, token) => {
                        self.send_push_msg(t, CIMessage::Push(PushCIMessage::ReqInviteGroup(s, gr, token)));
                    }
                    ReqCIMessage::ReqSureGroup(s, group) => {
                        self.group_send(group, CIMessage::Push(PushCIMessage::ReqSureGroup(s, group)));
                    }
                    ReqCIMessage::ReqRemoveUnitFromGroup(remove_unit, gid, remover) => {
                        let msg = CIMessage::Push(PushCIMessage::ReqRemoveUnitFromGroup(remove_unit, gid, remover));
                        self.group_send(gid, msg.clone());
                        self.send_push_msg(remove_unit, msg);
                    }
                    ReqCIMessage::ReqUpdateGroup(gid, us, gh) => {
                        self.useres_send(us, CIMessage::Push(PushCIMessage::ReqUpdateGroup(gid, gh)));
                    }
                    ReqCIMessage::ReqRemoveFriend(sender, target) => {
                        self.send_push_msg(target, CIMessage::Push(PushCIMessage::ReqRemoveFriend(sender)));
                    }
                    ReqCIMessage::IntoGroupReq(resquester, group_ref) => {
                        self.send_push_msg(group_ref.boss, CIMessage::Push(PushCIMessage::IntoGroupReq(resquester, group_ref)));
                    }
                }
            }
        }
    }
    pub fn get_data_ref(&self) -> Vec<ConnectBallRef> {
        let mut ret = vec![];
        for (u, _) in &self.pool {
            ret.push(ConnectBallRef {
                uid: *u
            });
        }
        ret
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PushCISystemReq {
    Close,
    ACK(u64)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PushCIMessage {
    Send(FromAddress, ChatMessage),
    ReqAddFriend(UserId, String),
    ReqSureFriend(UserId),
    ReqInviteGroup(UserId, GroupRef, String),
    SystemReq(PushCISystemReq),
    ReqSureGroup(UserId, GroupId),
    ReqRemoveUnitFromGroup(UserId, GroupId, UserId),
    ReqUpdateGroup(GroupId, Option<GroupHeader>),
    ReqRemoveFriend(UserId),
    IntoGroupReq(UserId,  GroupRef)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ReqCIMessage {
    Send(UserId, TargetAddress, ChatMessage), // 发送者 目标地址 信息
    ReqAddFriend(UserId, UserId, String), // 请求人 被请求者 Token
    ReqSureFriend(UserId, UserId), // UID UID
    ReqInviteGroup(UserId, UserId, GroupRef, String), // 邀请者 被邀请者 群引用 Token
    ReqSureGroup(UserId, GroupId), // 请求人 GID
    ReqRemoveUnitFromGroup(UserId, GroupId, UserId), // 被删除者 GID 删除者
    ReqUpdateGroup(GroupId, Vec<u64>, Option<GroupHeader>), // GID 群成员 群头
    ReqRemoveFriend(UserId, UserId), // 被删除者 删除者
    IntoGroupReq(UserId, GroupRef) // 请求人 群主
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CIMessage {
    Close(UserId),
    Req(ReqCIMessage),
    Push(PushCIMessage)
}

#[derive(Deserialize, Serialize)]
pub struct ConnectBallRef {
    pub uid: UserId
}

#[derive(Debug)]
pub struct ConnectBall {
    instance: Arc<Mutex<ConnectInstance>>,
    send: mpsc::Sender<CIMessage>,
    willremove: bool
}

impl ConnectBall {
    pub fn run(&mut self, offline_msg: Vec<CIMessage>) {
        let worker = self.instance.clone();
        thread::spawn(move || worker.lock().unwrap().work());
        for i in offline_msg {
            let _ = self.send.send(i);
        }
    }
}

#[derive(Debug)]
pub struct ConnectInstance {
    uid: u64,
    push_stream: Option<TcpStream>,
    req_stream: Option<TcpStream>,
    usm: Arc<Mutex<UserManagement>>,
    recv: Arc<Mutex<mpsc::Receiver<CIMessage>>>,
    sender: mpsc::Sender<CIMessage>
}

impl ConnectInstance {
    pub fn work(&mut self) {
        let tcpc = self.req_stream.take().unwrap();
        let usmc = self.usm.clone();
        let sender = self.sender.clone();
        let esender = self.sender.clone();
        let psender = self.sender.clone();
        let uid = self.uid;
        let ptcpc = self.push_stream.take().unwrap();
        let recvc = self.recv.clone();
        thread::spawn(move || {
            let mut ptcpc = ptcpc;
            loop {
                while let Ok(msg) = recvc.lock().unwrap().recv() {
                    if let CIMessage::Push(x) = &msg {
                        if let PushCIMessage::SystemReq(x) = x {
                            match x {
                                PushCISystemReq::Close => {
                                    println!("System-退出");
                                    psender.send(CIMessage::Push(PushCIMessage::SystemReq(PushCISystemReq::ACK(uid)))).unwrap();
                                    return;
                                }
                                _ => ()
                            }
                        }
                    }
                    Self::push_thread(&mut ptcpc, msg);
                }
            }
        });
        thread::spawn(move || {
                Self::req_thread(tcpc, usmc, sender, uid);
                println!("请求关闭");
                let _ = esender.send(CIMessage::Close(uid));
            }
        );
    }
    pub fn push_thread(tcp_stream: &mut TcpStream, recv: CIMessage) {
        if let CIMessage::Push(pci) = recv {
            match pci {
                PushCIMessage::SystemReq(_) => {}
                PushCIMessage::Send(su, c) => {
                    send(tcp_stream, NPushStream::Send(su, c));
                }
                PushCIMessage::ReqAddFriend(requester, token) => send(tcp_stream, NPushStream::AddFriendReq(requester, token)),
                PushCIMessage::ReqSureFriend(u) => send(tcp_stream, NPushStream::SureFriendReq(u)),
                PushCIMessage::ReqInviteGroup(s, t, token) => send(tcp_stream, NPushStream::InviteGroupReq(s, t, token)),
                PushCIMessage::ReqSureGroup(u, g) => send(tcp_stream, NPushStream::SureGroupReq(u, g)),
                PushCIMessage::ReqRemoveUnitFromGroup(remove_unit, gid, remover) => {
                    send(tcp_stream, NPushStream::RemoveUnitFromGroup(remove_unit, gid, remover));
                }
                PushCIMessage::ReqUpdateGroup(gid, gh) => send(tcp_stream, NPushStream::UpdateGroup(gid, gh)),
                PushCIMessage::ReqRemoveFriend(uid) => send(tcp_stream, NPushStream::RemoveFriend(uid)),
                PushCIMessage::IntoGroupReq(resquester, group_ref) => send(tcp_stream, NPushStream::IntoGroupReq(resquester, group_ref)),
            }
        }
    }        
    pub fn req_thread(mut tcp_stream: TcpStream, usm: Arc<Mutex<UserManagement>>, sender: Sender<CIMessage>, uid: u64) {
        loop {
            let ret = receive(&tcp_stream);
            if ret == "OVER".to_string() {
                return;
            }
            let ret: NReq = match serde_json::from_str(ret.as_str()) {
                Ok(r) => r,
                Err(_) => {
                    sender.send(CIMessage::Close(uid)).unwrap();
                    return;
                }
            };
            match ret {
                NReq::GetUserFromUid(u) => {
                    send(&mut tcp_stream, 
                        NReturnReq::GetUserFromUid(usm.lock().unwrap().find_user_ref(u))
                    )
                }
                NReq::GetGroupFromId(g) => {
                    send(&mut tcp_stream, NReturnReq::GetGroupFromId(usm.lock().unwrap().get_group(g)))
                }
                NReq::CreateGroup(n) => {
                    let idx = usm.lock().unwrap().create_group(uid, n);
                    send(&mut tcp_stream, NReturnReq::CreateGroup(idx));
                }
                NReq::GetGroupRefFromId(gid) => {
                    send(&mut tcp_stream, NReturnReq::GetGroupRefFromId(usm.lock().unwrap().get_group_ref(gid)));
                }
                NReq::GetGroupMember(gid) => {
                    let sendmsg = {if let Some(gh) = usm.lock().unwrap().get_group(gid) {
                        NReturnReq::GetGroupMember(Some(
                            GroupMember {
                                id: gid,
                                member: gh.user
                            }
                        ))
                    } else {
                        NReturnReq::GetGroupMember(None)
                    }};
                    send(&mut tcp_stream, sendmsg);
                }
                NReq::Single(x) => match x {
                    NReqSigle::Send(u, mut c) => {
                        if let Some(user_ref) = usm.lock().unwrap().find_user_ref(uid) {
                            c.sender = user_ref;
                        } else {
                            continue;
                        }
                        match &u {
                            TargetAddress::User(_) => {
                                sender.send(CIMessage::Req(ReqCIMessage::Send(uid, u, c))).unwrap();
                            }
                            TargetAddress::Group(gid) => {
                                if let Some(group_user) = usm.lock().unwrap().get_unit(*gid, uid) {
                                    c.sender = group_user.user.clone();
                                    sender.send(CIMessage::Req(ReqCIMessage::Send(uid, u, c))).unwrap();
                                } else {
                                    continue;
                                }
                            }
                        }
                    }
                    NReqSigle::AddFriendReq(u) => {
                        let mut reqt = UserFriendReq {
                            a: u,
                            b: uid,
                            token: String::new()
                        };
                        let idx = usm.lock().unwrap().invite_friend_token_map.iter().position(|x| x == &reqt);
                        let token = {
                            if idx.is_some() {
                                usm.lock().unwrap().invite_friend_token_map.get(idx.unwrap()).unwrap().token.clone()
                            } else {
                                let tok = uuid::Uuid::new_v4().to_string();
                                reqt.token = tok.clone();
                                usm.lock().unwrap().invite_friend_token_map.push(reqt);
                                tok
                            }
                        };
                        sender.send(CIMessage::Req(ReqCIMessage::ReqAddFriend(uid, u, token))).unwrap();
                    },
                    NReqSigle::SureFriendReq(u, token) => {
                        let reqt = UserFriendReq {
                            a: u,
                            b: uid,
                            token: String::new()
                        };
                        let idx = usm.lock().unwrap().invite_friend_token_map.iter().position(|x| x == &reqt);
                        if idx.is_none() {
                            continue;
                        }
                        let tok = usm.lock().unwrap().invite_friend_token_map.get(idx.unwrap()).unwrap().token.clone();
                        if token != tok {
                            continue;
                        }
                        usm.lock().unwrap().change_friend(uid, u, true);
                        sender.send(CIMessage::Req(ReqCIMessage::ReqSureFriend(uid, u))).unwrap();
                        let mut guard = usm.lock().unwrap();
                        if let Some(idx) = guard.invite_friend_token_map.iter().position(|x| x == &reqt) {
                            guard.invite_friend_token_map.remove(idx);
                        }
                    }
                    NReqSigle::InviteGroupReq(t, gi) => {
                        let group_ref = usm.lock().unwrap().get_group_ref(gi).clone();
                        if let Some(gr) = group_ref {
                            if gr.user.contains(&t) {
                                continue;
                            }
                            if !gr.user.contains(&uid) {
                                continue;
                            }
                            let token = {
                                if let Some(token) = usm.lock().unwrap().invite_group_token_map.get(&GroupUserAddress::to_string(gi, t)) {
                                    token.clone()
                                } else {
                                    let token = uuid::Uuid::new_v4().to_string();
                                    usm.lock().unwrap().invite_group_token_map.insert(GroupUserAddress::to_string(gi, t), token.clone());
                                    token
                                }
                            };
                            
                            sender.send(CIMessage::Req(ReqCIMessage::ReqInviteGroup(uid, t, gr, token))).unwrap();
                        }
                    }
                    NReqSigle::SureGroupReq(g, token) => {
                        let token_opt = usm.lock().unwrap().invite_group_token_map.get(&GroupUserAddress::to_string(g, uid)).cloned();
                        if let Some(tok) = token_opt {
                            if *tok != token {
                                continue;
                            }
                            usm.lock().unwrap().add_unit(g, uid);
                            sender.send(CIMessage::Req(ReqCIMessage::ReqSureGroup(uid, g))).unwrap();
                            usm.lock().unwrap().invite_group_token_map.remove(&GroupUserAddress::to_string(g, uid));
                        }
                    }
                    NReqSigle::RemoveUnitFromGroup(remove_unit, gid) => {
                        if remove_unit == uid {
                            continue;
                        }
                        let remover = usm.lock().unwrap().get_unit(gid, uid);
                        let beremove = usm.lock().unwrap().get_unit(gid, remove_unit);
                        if let Some(x) = remover {
                            if x.permission == GroupPermission::Chat {
                                continue;
                            }
                            if let Some(z) = beremove {
                                if x.permission <= z.permission {
                                    continue;
                                }
                            } else {
                                continue;
                            }
                            usm.lock().unwrap().remove_unit_from_group(remove_unit, gid);
                            sender.send(CIMessage::Req(ReqCIMessage::ReqRemoveUnitFromGroup(remove_unit, gid, uid))).unwrap();
                        }
                    }
                    NReqSigle::SetGroupUnitPermission(gid, usi, per) => {
                        let setter = usm.lock().unwrap().get_unit(gid, uid);
                        let beset = usm.lock().unwrap().get_unit(gid, usi);
                        if let Some(unit) = setter {
                            if let Some(be) = beset {
                                if be.permission == GroupPermission::All {
                                    continue;
                                }
                                if unit.permission == GroupPermission::Chat {
                                    continue;
                                }
                                usm.lock().unwrap().change_unit_permission(gid, usi, per);
                                let member = usm.lock().unwrap().get_group_member(gid).unwrap();
                                let group = usm.lock().unwrap().get_group(gid).unwrap();
                                sender.send(CIMessage::Req(ReqCIMessage::ReqUpdateGroup(
                                    gid, member, 
                                    Some(group)))
                                ).unwrap();
                            }
                        }
                    }
                    NReqSigle::DisbandGroup(gid) => {
                        let setter = usm.lock().unwrap().get_unit(gid, uid);
                        if let Some(u) = setter {
                            if u.permission != GroupPermission::All {
                                continue;
                            }
                            sender.send(CIMessage::Req(ReqCIMessage::ReqUpdateGroup(gid, usm.lock().unwrap().get_group_member(gid).unwrap(), None))).unwrap();
                            usm.lock().unwrap().remove_group(gid);
                        }
                    }
                    NReqSigle::RemoveSelfFromGroup(gid) => {
                        let setter = usm.lock().unwrap().get_unit(gid, uid);
                        if let Some(unit) = setter {
                            if unit.permission == GroupPermission::All {
                                continue;
                            }
                            usm.lock().unwrap().remove_unit_from_group(uid, gid);
                            sender.send(CIMessage::Req(ReqCIMessage::ReqRemoveUnitFromGroup(uid, gid, uid))).unwrap();
                        }
                    }
                    NReqSigle::RemoveFriend(remove) => {
                        usm.lock().unwrap().change_friend(uid, remove, false);
                        sender.send(CIMessage::Req(ReqCIMessage::ReqRemoveFriend(uid, remove))).unwrap();
                    }
                    NReqSigle::IntoGroupReq(gid) => {
                        if let Some(group_ref) = usm.lock().unwrap().get_group_ref(gid) {
                            sender.send(CIMessage::Req(ReqCIMessage::IntoGroupReq(uid, group_ref))).unwrap();
                        }
                    }
                    NReqSigle::SureIntoGroupReq(target, gid) => {
                        let per = {
                            if let Some(group_user) = usm.lock().unwrap().get_unit(gid, uid) {
                                group_user.permission
                            } else {
                                continue;
                            }
                        };
                        if !per.is_all() {
                            continue;
                        }
                        usm.lock().unwrap().add_unit(gid, target);
                        let member = usm.lock().unwrap().get_group_member(gid).unwrap();
                        if let Some(group_header) = usm.lock().unwrap().get_group(gid) {
                            sender.send(CIMessage::Req(ReqCIMessage::ReqUpdateGroup(
                                gid, 
                                member,
                                Some(group_header)
                            ))).unwrap();
                        }
                    }
                }
            };
        }
    }
}

pub enum MOP {
    Boost(u64)
}

#[derive(Debug)]
pub struct ObserverPool {
    pub observer_pool: HashMap<u64, Option<ObserveConnectionInstance>>,
    _sender: Sender<MOP>,
    recv: Receiver<MOP>
}

impl ObserverPool {
    pub fn new() -> Self {
        let (sd, rv) = mpsc::channel();
        Self {
            observer_pool: HashMap::new(),
            _sender: sd,
            recv: rv
        }
    }
    pub fn add_observer(&mut self, uid: u64) -> String {
        let oci = ObserveConnectionInstance::new(self._sender.clone(), uid);
        let token = oci.token.clone();
        self.observer_pool.insert(uid, Some(oci));
        token
    }
    pub fn find_observer(&mut self, uid: u64) -> Option<&mut ObserveConnectionInstance> {
        let ret = self.observer_pool.get_mut(&uid);
        match ret {
            Some(op) => match op {
                Some(v) => Some(v),
                None => None
            }
            None => None
        }
    }
    pub fn watch(&mut self, online_pool: Arc<Mutex<OnlinePool>>) {
        while let Ok(m) = self.recv.try_recv() {
            let MOP::Boost(u) = m;
            println!("用户{u},升入在线池");
            let ins = self.find_observer(u).unwrap();
            online_pool.lock().unwrap().add_instance(ins.push_stream.take().unwrap(), ins.req_stream.take().unwrap(), u);
            self.observer_pool.remove(&u);
            
        }
    }
    pub fn get_data_ref(&self) -> Vec<ObserveConnectionInstanceRef> {
        let mut ret = vec![];
        for (u, o) in &self.observer_pool {
            if let Some(x) = o {
                ret.push(ObserveConnectionInstanceRef {
                    token: x.token.clone(),
                    uid: *u
                });
            }
        }
        ret
    }
}

#[derive(Deserialize, Serialize)]
pub struct ObserveConnectionInstanceRef {
    pub token: String,
    pub uid: u64
}

#[derive(Debug)]
pub struct ObserveConnectionInstance {
    push_stream: Option<TcpStream>,
    req_stream: Option<TcpStream>,
    pub token: String,
    send: Sender<MOP>,
    uid: u64
}

impl ObserveConnectionInstance {
    pub fn new(send: Sender<MOP>, uid: u64) -> Self {
        Self {
            push_stream: None,
            req_stream: None,
            token: Uuid::new_v4().to_string(),
            send: send,
            uid
        }
    }
    pub fn observe(&mut self) {
        if self.push_stream.is_some() && self.req_stream.is_some() {
            println!("UID={} 观察池已成功匹配", self.uid);
            self.send.send(MOP::Boost(self.uid)).unwrap();
        }
    }
    pub fn add_push(&mut self, tcp: TcpStream) {
        self.push_stream = Some(tcp);
        self.observe();
    }
    pub fn add_req(&mut self, tcp: TcpStream) {
        self.req_stream = Some(tcp);
        self.observe();
    }
}