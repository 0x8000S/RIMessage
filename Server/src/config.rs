use std::{env, error::Error, fs, io::{self}, time::Duration};

use serde::{Deserialize, Serialize};

use crate::{connect_instance::OfflineMessagePool, user::UserManagement};


const CONFIG_NAME: &str = "RIMSConfig.json";
const DATA_NAME: &str = "RIMSData.json";

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct RIMSConfig {
	pub save_time: Duration,
	pub ip_address: String,
	pub port: String
}

#[derive(Serialize, Deserialize, Default)]
pub struct DataUnion {
	pub usm: UserManagement,
	pub oflp: OfflineMessagePool
}

impl Default for RIMSConfig {
	fn default() -> Self {
		Self {
			save_time: Duration::from_mins(5),
			ip_address: "0.0.0.0".to_string(),
			port: "7878".to_string()
		}
	}
}

pub fn load_config_file() -> Result<RIMSConfig, Box<dyn Error>> {
	println!("Load Config File");
	let path = env::current_dir()?.join(CONFIG_NAME);
	match fs::exists(&path) {
		Ok(b) => {
			if !b {
				println!("配置文件不存在,将会以默认配置创建");
				fs::write(&path, serde_json::to_string(&RIMSConfig::default()).unwrap())?;
			}
		}
		Err(e) => return Err(Box::new(e))
	}
	let config = fs::read_to_string(path)?;
	let ret: RIMSConfig = serde_json::from_str(&config)?;
	Ok(ret)
}

//
// pub fn save_config_file(cfg: RIMSConfig) -> Result<(), Box<dyn Error>> {
// 	let path = env::current_dir()?.join(CONFIG_NAME);
// 	let ret = serde_json::to_string(&cfg)?;
// 	fs::write(path, ret)?;
// 	Ok(())
	
// }

pub fn load_data() -> io::Result<DataUnion> {
	println!("Load Data File");
	let path = env::current_dir()?.join(DATA_NAME);
	match fs::exists(&path) {
		Ok(b) => {
			if !b {
				println!("数据文件不存在,将会以默认配置创建");
				fs::write(&path, serde_json::to_string(&DataUnion::default()).unwrap())?;
			}
		}
		Err(e) => return Err(e)
	}
	let data = fs::read_to_string(path)?;
	let ret: DataUnion = serde_json::from_str(&data)?;
	Ok(ret)
}

pub fn save_data(usm: UserManagement, oflp: OfflineMessagePool) -> Result<(), Box<dyn Error>> {
	let data = DataUnion {
		usm,
		oflp
	};
	let path = env::current_dir()?.join("TSD.tmp");
	let wpath = env::current_dir()?.join(DATA_NAME);
	let data = serde_json::to_string(&data)?;
	fs::write(&path, data)?;
	fs::rename(path, wpath)?;
	Ok(())
}