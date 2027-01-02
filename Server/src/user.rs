use std::collections::HashMap;

use Message::{GroupHeader, GroupId, GroupPermission, GroupRef, GroupUnit, ReturnNLoginReq, UserFriendReq, UserId, UserInfo, UserRef};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct UserManagement {
    user: HashMap<UserId, UserInfo>,
    group: HashMap<GroupId, GroupHeader>,
    next_user_id: u64,
    next_group_id: u64,
    pub invite_group_token_map: HashMap<String, String>,
    pub invite_friend_token_map: Vec<UserFriendReq>
}

impl Default for UserManagement {
    fn default() -> Self {
        Self {
            user: HashMap::new(),
            group: HashMap::new(),
            next_user_id: 1,
            next_group_id: 1,
            invite_friend_token_map: Vec::new(),
            invite_group_token_map: HashMap::new()
        }
    }
}

impl UserManagement {
    pub fn new() -> Self {
        UserManagement {
            user: HashMap::new(),
            group: HashMap::new(),
            next_user_id: 1,
            next_group_id: 1,
            invite_group_token_map: HashMap::new(),
            invite_friend_token_map: Vec::new()
        }
    }
    fn get_next_uid(&mut self) -> u64 {
        let ret = self.next_user_id;
        self.next_user_id += 1;
        ret
    }
    fn get_next_gid(&mut self) -> u64 {
        let ret = self.next_group_id;
        self.next_group_id += 1;
        ret
    }
    pub fn new_user(&mut self, name: String, password: String) -> UserInfo {
        UserInfo {
            uid: self.get_next_uid(),
            name,
            friend: Vec::new(),
            password,
            group: Vec::new()
        }
    }
    pub fn add_new_user(&mut self, user: UserInfo) -> ReturnNLoginReq {
        let uid = user.uid;
        self.user.insert(user.uid, user);
        ReturnNLoginReq::UserCreateOK(uid)
    }
    pub fn find_user(&self, uid: u64) -> Option<UserInfo> {
        match self.user.get(&uid) {
            Some(u) => Some(u.clone()),
            None => None
        }
    }
    pub fn get_mut_user(&mut self, uid: UserId) -> Option<&mut UserInfo> {
        self.user.get_mut(&uid)
    }
    pub fn find_user_ref(&self, uid: UserId) -> Option<UserRef> {
        if let Some(x) = self.user.get(&uid) {
            Some(x.to_ref())
        } else {
            None
        }
    }
    pub fn change_friend(&mut self, p: UserId, c: UserId, state: bool) {
        if let Some(a) = self.find_user_ref(c) {
            if let Some(b) = self.find_user_ref(p) {
                if state {
                    self.get_mut_user(p).unwrap().add_friend(a);
                    self.get_mut_user(c).unwrap().add_friend(b);
                } else {
                    self.get_mut_user(p).unwrap().remove_friend(a);
                    self.get_mut_user(c).unwrap().remove_friend(b);
                }
            }
        }
    }
    pub fn get_all_user_ref(&mut self) -> Vec<UserRef> {
        self.user.iter().map(|x| x.1.to_ref()).collect()
    }
    pub fn create_group(&mut self, boss: UserId, name: String) -> GroupRef {
        let idx = self.get_next_gid();
        if let Some(x) = self.user.get_mut(&boss) {
            x.group.push(GroupRef {
                name: name.clone(),
                id: idx,
                user: vec![boss],
                boss: boss
            });
            self.group.insert(
                idx,
                GroupHeader {
                id: idx,
                name: name.clone(),
                user: vec![
                    GroupUnit {
                            user: x.to_ref(),
                            permission: GroupPermission::All
                        }
                    ]
                }      
            );
            return GroupRef {
                name: name.clone(),
                id: idx,
                user: vec![boss],
                boss: boss
            }
        }
        GroupRef::default()
    }
    pub fn add_unit(&mut self, group: GroupId, unit: UserId) {
        if let Some(x) = self.group.get_mut(&group) {
            if let Some(u) = self.user.get_mut(&unit) {
                u.add_group(x.to_ref());
                if let None = x.user.iter().find(|z| z.user.uid == unit) {
                    x.user.push(GroupUnit {
                        user: u.to_ref(),
                        permission: GroupPermission::Chat
                    });
                    if let Some(v) = self.get_group_member(group) {
                        for u in v {
                            if let Some(ui) = self.get_mut_user(u) {
                                ui.get_mut_group(group).unwrap().user.push(unit);
                            }
                        }
                    }
                }
            }
        }
    }
    pub fn change_unit_permission(&mut self, group: GroupId, user: UserId, state: GroupPermission) {
        if let Some(x) = self.group.get_mut(&group) {
            if let Some(unit) = x.user.iter_mut().find(|z| z.user.uid == user) {
                unit.permission = state;
            }
        }
    }
    pub fn get_unit(&mut self, group: GroupId, user: UserId) -> Option<GroupUnit> {
        if let Some(x) = self.group.get_mut(&group) {
            if let Some(unit) = x.user.iter_mut().find(|z| z.user.uid == user) {
                return Some(unit.clone());
            }
        }
        None
    }
    pub fn remove_group(&mut self, group: GroupId) {
        let grouph = self.get_mut_group(group);
        if let Some(gr) = grouph.cloned() {
            for u in gr.user {
                if let Some(ur) = self.get_mut_user(u.user.uid) {
                    ur.remove_group(group);
                }
            }
        }
        self.group.remove(&group);
    }
    pub fn remove_unit_from_group(&mut self, uid: UserId, group: GroupId) {
        if let Some(idx) = self.get_mut_group(group) {
            idx.remov_unit(uid);
        }
        if let Some(u) = self.get_mut_user(uid) {
            u.remove_group(group);
        }
        if let Some(g) = self.get_group_member(group) {
            for i in g {
                if let Some(user) = self.get_mut_user(i) {
                    user.remove_unit_from_group(group, uid);
                }
            }
        }
    }
    pub fn get_group(&self, group: GroupId) -> Option<GroupHeader> {
        if let Some(gr) = self.group.get(&group) {
            return Some(gr.clone())
        }
        None
    }
    pub fn get_mut_group(&mut self, group: GroupId) -> Option<&mut GroupHeader> {
        if let Some(gr) = self.group.get_mut(&group) {
            return Some(gr)
        }
        None
    }
    pub fn get_group_ref(&self, group: GroupId) -> Option<GroupRef> {
        if let Some(gr) = self.group.get(&group) {
            return Some(gr.to_ref())
        }
        None
    }
    pub fn get_group_member(&self, group: GroupId) -> Option<Vec<u64>> {
        if let Some(gh) = self.group.get(&group) {
            let ret: Vec<u64> = gh.user.iter().map(|x| x.user.uid).collect();
            return Some(ret);
        }
        None
    }
    pub fn get_group_administrator(&self, group: GroupId) -> Option<Vec<u64>> {
        if let Some(gh) = self.group.get(&group) {
            let ret: Vec<u64> = gh.user.iter().filter(|x| x.permission == GroupPermission::All || x.permission == GroupPermission::Administrator).map(|x| x.user.uid).collect();
            return Some(ret);
        }
        None
    }
}
