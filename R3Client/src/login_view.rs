use std::{fmt::Display, net::TcpStream};

use Message::{LoginReqState, LoginRequest, ReturnNLoginReq, UserInfo, send_receive};

use crate::alert::{CustomAlert, check_login_ret};

#[derive(PartialEq, Eq)]
enum LoginState {
    Login,
    SignUp
}

impl Display for LoginState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoginState::Login => write!(f, "登录"),
            LoginState::SignUp => write!(f, "注册")
        }
    }
}

pub struct Login {
    address: String,
    pub user: UserInfo,
    pub req: TcpStream,
    pub push: Option<TcpStream>,
    name: String,
    password: String,
    state: LoginState,
    alert: CustomAlert,
    token: String
}

impl Default for Login {
    fn default() -> Self {
        let address = String::from("127.0.0.1:7878");
        let req = TcpStream::connect(&address).unwrap();
        Self { 
            address: address,
            req: req,
            push: None,
            name: String::new(),
            password: String::new(),
            state: LoginState::Login,
            alert: CustomAlert::new("LSMSG".to_string()),
            user: UserInfo::default(),
            token: String::new()
        }
    }
}

impl Login {
    pub fn new(address: String) -> Self {
        let req = TcpStream::connect(&address).unwrap();
        Self { 
            address: address,
            req: req,
            push: None,
            name: String::new(),
            password: String::new(),
            state: LoginState::Login,
            alert: CustomAlert::new("LSMSG".to_string()),
            user: UserInfo::default(),
            token: String::new()
        }
    }
    fn popup_definition(&mut self, ui: &mut cpui::Ui<'_>) -> bool {
        ui.alert_dialog("UserNotFound", "用户未找到").description("请检查你的UID输入");
        ui.alert_dialog("PasswordError", "密码错误").description("请检查你的密码输入");
        ui.alert_dialog("NotNumber", "非法输入").description("请输入一个正整数").danger();
        ui.dialog("ErrorExit").title("致命错误!").children(|ui| {
            ui.text("不可挽回的错误");
            if ui.button("退出").danger().self_end().clicked() {
                ui.quit();
            }
        });
        let mut ready = false;
        ui.dialog("RequestConnectFail").title("事务连接失败!").children(|ui| {
            ui.column().w_fill().gap_y(4).children(|ui| {
                ui.text("重试还是退出");
                ui.row().w_fill().gap_x(4).children(|ui| {
                    ui.spacer();
                    if ui.button("退出").clicked() {
                        ui.quit();
                    }
                    if ui.button("重试").primary().clicked() {
                        if self.conversion_boost(ui) {
                            ui.close_dialog("RequestConnectFail");
                            if self.conversion_boost_push(ui) {
                                ui.close_dialog("PushConnectFail");
                                ready = true;
                            } else {
                                ui.open_dialog("PushConnectFail");
                            }
                        }
                    }
                });
            });
        });
        ui.dialog("PushConnectFail").title("推流连接失败!").children(|ui| {
            ui.column().w_fill().gap_y(4).children(|ui| {
                ui.text("重试还是退出");
                ui.row().w_fill().gap_x(4).children(|ui| {
                    ui.spacer();
                    if ui.button("退出").clicked() {
                        ui.quit();
                    }
                    if ui.button("重试").primary().clicked() {
                        if self.conversion_boost_push(ui) {
                            ui.close_dialog("PushConnectFail");
                            ready = true;
                        }
                    }
                });
            });
        });
        if ui.dialog_dismissed("ErrorExit") {
            ui.open_dialog("ErrorExit");
        }
        if ui.dialog_dismissed("RequestConnectFail") {
            ui.open_dialog("RequestConnectFail");
        }
        if ui.dialog_dismissed("PushConnectFail") {
            ui.open_dialog("PushConnectFail");
        }
        ready
    }
    fn login(&mut self, ui: &mut cpui::Ui<'_>) -> bool {
        if let Ok(uid) = self.name.parse::<u64>() {
            let ret = send_receive(&mut self.req, LoginRequest {
                name: String::new(),
                uid,
                password: self.password.clone(),
                state: LoginReqState::Login
            });
            let ret = match check_login_ret(ui, ret) {
                Some(r) => r,
                None => return false
            };
            match ret {
                ReturnNLoginReq::OK(user, token) => {
                    self.user = user.clone();
                    self.token = token.clone();
                    self.alert.show(String::from("登录成功"), format_args!("User: {:?}\nToken: {}", user, token).to_string(), ui);
                    if !self.conversion_boost(ui) {
                        ui.open_dialog("RequestConnectFail");
                        return false;
                    }
                    if !self.conversion_boost_push(ui) {
                        ui.open_dialog("PushConnectFail");
                        return false;
                    }
                    return true
                }
                ReturnNLoginReq::UserNotFound => {
                    ui.open_dialog("UserNotFound");
                },
                ReturnNLoginReq::PasswordError => {
                    ui.open_dialog("PasswordError");
                },
                _ => {}
            }
        } else {
            ui.open_dialog("NotNumber");   
        }
        false
    }
    fn conversion_boost(&mut self, ui: &mut cpui::Ui<'_>) -> bool {
        let ret = send_receive(&mut self.req, LoginRequest {
            uid: self.user.uid,
            password: String::new(),
            name: String::new(),
            state: LoginReqState::ConversionBoost
        });
        let ret = match check_login_ret(ui, ret) {
            Some(r) => r,
            None => return false
        };
        if let ReturnNLoginReq::ConversionBoostSuccessful = ret {
            ui.toast("事务已连接").success();
            return true
        } else {
            return false
        }
    }
    fn conversion_boost_push(&mut self, ui: &mut cpui::Ui<'_>) -> bool {
        if let Ok(mut ps) = TcpStream::connect(&self.address) {
            let ret = send_receive(&mut ps, LoginRequest {
                uid: self.user.uid,
                password: String::new(),
                name: String::new(),
                state: LoginReqState::ConversionSendStream(self.token.clone())
            });
            let ret = match check_login_ret(ui, ret) {
                Some(r) => r,
                None => return false
            };
            if let ReturnNLoginReq::ConversionSendStreamSuccessful = ret {
                self.push = Some(ps);
                ui.toast("推流已连接").success();
                return true;
            } else {
                return false;
            }
        } else {
            return false;
        }
    }
    fn sigup(&mut self, ui: &mut cpui::Ui<'_>) {
        let ret = send_receive(&mut self.req, LoginRequest {
            uid: 0,
            name: self.name.clone(),
            password: self.password.clone(),
            state: LoginReqState::SignUp
        });
        let ret: ReturnNLoginReq = serde_json::from_str(&ret).unwrap();
        if let ReturnNLoginReq::UserCreateOK(uid) = ret {
            self.alert.show(String::from("注册成功"), format_args!("UID: {uid}").to_string(), ui);
        }
    }
    pub fn ui(&mut self, ui: &mut cpui::Ui<'_>) -> bool {
        return ui.column().fill().center().children(|ui| {
            return ui.card().w(400).gap(8).center().children(|ui| {
                ui.text(&self.state).font_bold().text_size(24);
                ui.field(
                    (self.state!=LoginState::Login)
                    .then(||"用户名")
                    .unwrap_or_else(|| "UID"))
                    .children(|ui| {
                        ui.text_input(&mut self.name);
                });
                ui.field("密码").children(|ui| {
                    ui.text_input(&mut self.password).password().revealable();
                });
                match &self.state {
                    LoginState::Login => {
                        if ui.button("注册").small().ghost().clicked() {
                            self.state = LoginState::SignUp;
                            self.name.clear();
                            self.password.clear();
                        }
                        if ui.button("登录").primary().clicked() {
                            if self.name.trim().is_empty() {
                                self.alert.show("请输入用户名".to_string(), "用户名不可为空".to_string(), ui);
                            } else if self.password.trim().is_empty() {
                                self.alert.show("请输入密码".to_string(), "密码不可为空".to_string(), ui);
                            } else {
                                return self.login(ui);
                            }
                        }
                    }
                    LoginState::SignUp => {
                        if ui.button("登录").small().ghost().clicked() {
                            self.state = LoginState::Login;
                            self.name.clear();
                            self.password.clear();
                        }
                        if ui.button("注册").primary().clicked() {
                            if self.name.trim().is_empty() {
                                self.alert.show("请输入用户名".to_string(), "用户名不可为空".to_string(), ui);
                            } else if self.password.trim().is_empty() {
                                self.alert.show("请输入密码".to_string(), "密码不可为空".to_string(), ui);
                            } else {
                                self.sigup(ui);
                            }
                        }
                    }
                }
                self.alert.definition(ui);
                if self.popup_definition(ui) {
                    return true;
                }
                return false
            });
        });
    }
}
