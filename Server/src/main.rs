mod user;
mod connect_instance;
mod config;
use std::error::Error;
use std::io::{Write, stderr};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::{env, thread};
use std::thread::sleep;
use std::time::Duration;
use serde::{Deserialize, Serialize};
use user::UserManagement;
use Message::{LoginReqState, LoginRequest, ReturnNLoginReq, UserRef, receive, send};
use crate::config::{RIMSConfig, load_config_file, load_data};
use crate::connect_instance::{ConnectBallRef, ObserveConnectionInstanceRef, ObserverPool, OnlinePool};

struct Server {
    online_pool: Arc<Mutex<OnlinePool>>,
    usm: Arc<Mutex<UserManagement>>,
    tcp_listener: TcpListener,
    observer_pool: Arc<Mutex<ObserverPool>>,
    config: RIMSConfig
}

#[derive(Deserialize, Serialize)]
struct ServerState {
    user: Vec<UserRef>,
    online: Vec<ConnectBallRef>,
    obse: Vec<ObserveConnectionInstanceRef>
}

#[derive(Debug)]
struct ServerFA {
    tcp: TcpStream,
    usm: Arc<Mutex<UserManagement>>,
    op: Arc<Mutex<ObserverPool>>,
    olp: Arc<Mutex<OnlinePool>>
}

impl Server {
    fn new() -> Result<Self, Box<dyn Error>> {
        let data = match load_data() {
            Ok(d) => d,
            Err(e) => return Err(Box::new(e))
        };
        let config = match load_config_file() {
            Ok(c) => c,
            Err(e) => return Err(e)
        };
        let usm = Arc::new(Mutex::new(data.usm));
        let address = format!("{}:{}", config.ip_address, config.port);
        println!("监听: {address}");
        Ok(Self {
            online_pool: Arc::new(Mutex::new(OnlinePool::new(usm.clone(), Arc::new(Mutex::new(data.oflp)), &config))),
            usm,
            tcp_listener: TcpListener::bind(address).unwrap(),
            observer_pool: Arc::new(Mutex::new(ObserverPool::new())),
            config
        })
    }
    fn listener(&mut self) {
        let opc = self.observer_pool.clone();
        let olpc = self.online_pool.clone();
        thread::spawn(move || {
            loop {
                opc.lock().unwrap().watch(olpc.clone());
                sleep(Duration::from_millis(800));
            }
        });
        let oplcc = self.online_pool.clone();
        thread::spawn(move || {
            loop {
                // println!("START CLEAR");
                oplcc.lock().unwrap().message_stream();
                // println!("FINAL CLEAR");
                sleep(Duration::from_millis(1));
            }
        });
        for i in self.tcp_listener.incoming() {
            println!("新连接");
            let i = i.unwrap();
            let usmc = self.usm.clone();
            let opc = self.observer_pool.clone();
            let olpc = self.online_pool.clone();
            thread::spawn(move || {
                Server::handling_request(ServerFA {
                    tcp: i,
                    usm: usmc,
                    op: opc,
                    olp: olpc
                })
            });
        }
    }
    fn handling_request(mut sfa: ServerFA) {
        loop {
            let msg = receive(&sfa.tcp);
            if msg == "OVER".to_string() {
                return;
            }
            println!("收到请求: {msg}");
            if msg.is_empty() {
                continue;
            }
            if msg == "GetServerState\n" {
                let user = sfa.usm.lock().unwrap().get_all_user_ref();
                let online = sfa.olp.lock().unwrap().get_data_ref();
                let obse = sfa.op.lock().unwrap().get_data_ref();
                send(&mut sfa.tcp, ServerState {
                    user: user,
                    online: online,
                    obse: obse
                });
                continue;
            }
            let req: LoginRequest = serde_json::from_str(msg.trim()).unwrap();
            match &req.state {
                LoginReqState::Login => Server::login(&req, &mut sfa),
                LoginReqState::SignUp => Server::signup(&req, &mut sfa),
                LoginReqState::ConversionBoost => {
                    if let Some(o) = &mut sfa.op.lock().unwrap().find_observer(req.uid) {
                        send(&mut sfa.tcp, ReturnNLoginReq::ConversionBoostSuccessful);
                        o.add_req(sfa.tcp);
                        return;
                    }
                    send(&mut sfa.tcp, ReturnNLoginReq::ConversionBoostFail);
                },
                LoginReqState::ConversionSendStream(token) => {
                    if let Some(o) = sfa.op.lock().unwrap().find_observer(req.uid) {
                        if o.token == *token {
                            send(&mut sfa.tcp, ReturnNLoginReq::ConversionSendStreamSuccessful);
                            o.add_push(sfa.tcp);
                            return;
                        }
                    }
                    send(&mut sfa.tcp, ReturnNLoginReq::ConversionSendStreamFail);
                }
            };
            println!("完成请求处理!");
        }
    }
    pub fn login(req: &LoginRequest, sfa: &mut ServerFA) {
        let user = sfa.usm.lock().unwrap().find_user(req.uid);
        let msg = {
            if let Some(u) = user {
                if u.password == req.password {
                    let token = sfa.op.lock().unwrap().add_observer(u.uid);
                    ReturnNLoginReq::OK(u.clone(), token)
                } else {
                    ReturnNLoginReq::PasswordError
                }
            } else {
                ReturnNLoginReq::UserNotFound
            }
        };
        send(&mut sfa.tcp, msg);
    }
    pub fn signup(req: &LoginRequest, sfa: &mut ServerFA) {
        let ui = sfa.usm.lock().unwrap().new_user(req.name.clone(), req.password.clone());
        send(&mut sfa.tcp, sfa.usm.lock().unwrap().add_new_user(ui));
    }
}

fn main() {
    let arg:Vec<_> = env::args().collect();
    if arg.len() == 2 {
        if arg[1] == "init" {
            match load_config_file() {
                Ok(_) => {},
                Err(e) => {
                    println!("Init失败: {e}");
                    return;
                }
            }
        }
    }
    let mut sver = match Server::new() {
        Ok(s) => s,
        Err(e) => {
            stderr().write(&format!("错误: {}\n启动失败", e).into_bytes()).unwrap();
            return;
        }
    };
    sver.listener();
}
