use std::{sync::{Arc, Mutex}, time::Duration};

use cpui::Color;

use crate::tool::{CustomTheme, RColor, ThemeMode};

#[derive(PartialEq)]
enum AccentMode {
	FromSystem,
	Custom
}

pub struct Setting {
	save_time: u64,
	theme_mode: ThemeMode,
	accent: Color,
	accent_mode: AccentMode
}

impl Setting {
	pub fn new() -> Self {
		Self {
			save_time: 20,
			theme_mode: ThemeMode::Auto,
			accent: Color::hex(0xFFFFFF),
			accent_mode: AccentMode::FromSystem
		}
	}
	pub fn ui(&mut self, ui: &mut cpui::Ui<'_>, save_time: Arc<Mutex<Duration>>, theme: Arc<Mutex<CustomTheme>>) {
		self.save_time = save_time.lock().unwrap().as_secs() / 60;
		self.theme_mode = theme.lock().unwrap().mode.clone();
		self.accent = match &theme.lock().unwrap().accent {
			Some(c) => c.to_color(),
			None => ui.theme().accent
		};
		if theme.lock().unwrap().accent.is_none() {
			self.accent_mode = AccentMode::FromSystem
		} else {
			self.accent_mode = AccentMode::Custom;
		}
		ui.column().fill().p(4).gap(4).children(|ui| {
			ui.title("设置").text_size(24);
			ui.separator();
			ui.scroll().h_fill().flex_col().gap_y(8).children(|ui| {
				ui.title("外观");
				ui.field("主题模式").children(|ui| {
					ui.radio_group(&mut self.theme_mode).horizontal().children(|group| {
						group.item(ThemeMode::Auto, "跟随系统");
						group.item(ThemeMode::Light, "亮色");
						group.item(ThemeMode::Dark, "暗色");
					});
				});
				ui.field("主题色").children(|ui| {
					ui.segmented(&mut self.accent_mode).children(|group| {
						group.item(AccentMode::FromSystem, "跟随系统");
						group.item(AccentMode::Custom, "自定义");
					});
					if self.accent_mode == AccentMode::Custom {
						ui.color_picker(&mut self.accent);
					}
				});
				ui.title("高级");
				ui.field("保存频率").children(|ui| {
					ui.number_input(&mut self.save_time, 1..=60).prefix("分钟");
				});
			});
		});
		*save_time.lock().unwrap() = Duration::from_mins(self.save_time);
		if theme.lock().unwrap().mode != self.theme_mode {
			theme.lock().unwrap().mode = self.theme_mode.clone();
		}
		let is_theme_accent_color_eq = {
			if let Some(c) = &theme.lock().unwrap().accent {
				c.to_color() == self.accent && self.accent_mode == AccentMode::Custom
			} else {
				self.accent_mode == AccentMode::FromSystem
			}
		};
		if !is_theme_accent_color_eq {
			if self.accent_mode == AccentMode::Custom {
				theme.lock().unwrap().accent = Some(RColor::from_color(self.accent));
			} else {
				theme.lock().unwrap().accent = None;
			}
		}
	}
}