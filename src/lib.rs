//! Sunrise Resourcify: an in-game Modrinth browser and updater for resource packs, data packs
//! and shader packs, ported from DeDiamondPro/Resourcify.

mod api;
mod config;
mod downloads;
mod state;
mod tls;
mod ui;
mod util;

use crate::api::PackType;
use crate::config::Config;
use crate::state::{AppState, Msg, MOD_ID};
use mod_api::client::widgets::{Button, ButtonState};
use mod_api::{
    ClientHost, ClientTickPostEvent, Flow, Hooks, ScreenCharTypedPreEvent,
    ScreenInitPostEvent, ScreenKeyPressedPreEvent, ScreenMouseButtonPressedPreEvent,
    ScreenMouseScrolledPreEvent, ScreenRenderPostEvent, Text,
};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};

pub struct Mod {
    state: Arc<Mutex<AppState>>,
    tx: Sender<Msg>,
    rx: Mutex<Receiver<Msg>>,
}

impl Default for Mod {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            state: Arc::new(Mutex::new(AppState::default())),
            tx,
            rx: Mutex::new(rx),
        }
    }
}

#[mod_api::sunrise_mod]
impl Hooks for Mod {
    fn client_tick_post(&self, host: &mut dyn ClientHost, _event: &mut ClientTickPostEvent) {
        let mut state = self.state.lock().unwrap();
        if !state.initialized {
            let config_dir = host.config_dir().to_path_buf();
            let instance_dir = host.instance_dir();
            state.config = Config::load(&config_dir);
            state.config_dir = config_dir;
            state.instance_dir = instance_dir;
            state.initialized = true;
        }
        let msgs: Vec<Msg> = {
            let rx = self.rx.lock().unwrap();
            rx.try_iter().collect()
        };
        for msg in msgs {
            state.handle_msg(msg, host);
        }
        state.tick();
    }

    fn screen_init_post(&self, _host: &dyn ClientHost, event: &mut ScreenInitPostEvent<'_>) {
        let screen = event.screen;
        if screen.mod_screen == Some(MOD_ID) {
            return;
        }
        let is_pack = matches!(
            screen.id,
            "packs" | "resource_packs" | "data_packs" | "shader_packs"
        );
        let is_title = screen.id == "title";
        let is_options = screen.id == "options";
        if !is_pack && !is_title && !is_options {
            return;
        }
        let mut default_type = PackType::ResourcePack;
        if is_options {
            let mut text = String::new();
            for child in event.widgets.children() {
                if let Some(message) = &child.message {
                    collect_text(message, &mut text);
                    text.push('\n');
                }
            }
            let lower = text.to_ascii_lowercase();
            if lower.contains("shader options")
                || lower.contains("shader_options")
                || lower.contains("pick a shader pack")
            {
                default_type = PackType::ShaderPack;
            }
        }
        let [sx, sy, sw, _sh] = screen.rect;
        let rect = [sx + sw - 94.0, sy + 6.0, 86.0, 20.0];
        let state = Arc::clone(&self.state);
        let tx = self.tx.clone();
        event.widgets.add_button(Button::new(
            rect,
            Text::literal("Resourcify"),
            move |_b: &mut ButtonState, host: &mut dyn ClientHost| {
                {
                    let mut s = state.lock().unwrap();
                    s.open_browse(&tx, default_type);
                }
                host.mod_screen_open_child(MOD_ID);
            },
        ));
    }

    fn screen_render_post(&self, _host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        if event.screen.mod_screen != Some(MOD_ID) {
            return;
        }
        let mut state = self.state.lock().unwrap();
        let mouse = event.screen.mouse;
        ui::render(&mut state, &self.tx, event.draw, mouse);
    }

    fn screen_mouse_button_pressed_pre(
        &self,
        host: &mut dyn ClientHost,
        event: &mut ScreenMouseButtonPressedPreEvent<'_>,
    ) -> Flow {
        if event.screen.mod_screen != Some(MOD_ID) {
            return Flow::Continue;
        }
        let mouse = event.screen.mouse;
        let mut state = self.state.lock().unwrap();
        let handled = ui::on_click(&mut state, &self.tx, host, mouse, event.button);
        drop(state);
        if handled {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }

    fn screen_mouse_scrolled_pre(
        &self,
        _host: &mut dyn ClientHost,
        event: &mut ScreenMouseScrolledPreEvent<'_>,
    ) -> Flow {
        if event.screen.mod_screen != Some(MOD_ID) {
            return Flow::Continue;
        }
        let mut state = self.state.lock().unwrap();
        let handled = ui::on_scroll(&mut state, event.scroll[1]);
        drop(state);
        if handled {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }

    fn screen_key_pressed_pre(
        &self,
        _host: &mut dyn ClientHost,
        event: &mut ScreenKeyPressedPreEvent<'_>,
    ) -> Flow {
        if event.screen.mod_screen != Some(MOD_ID) {
            return Flow::Continue;
        }
        let mut state = self.state.lock().unwrap();
        let handled = ui::on_key(&mut state, &self.tx, event.key);
        drop(state);
        if handled {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }

    fn screen_char_typed_pre(
        &self,
        _host: &mut dyn ClientHost,
        event: &mut ScreenCharTypedPreEvent<'_>,
    ) -> Flow {
        if event.screen.mod_screen != Some(MOD_ID) {
            return Flow::Continue;
        }
        let mut state = self.state.lock().unwrap();
        let handled = ui::on_char(&mut state, event.c, event.modifiers);
        drop(state);
        if handled {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }
}

fn collect_text(text: &Text, out: &mut String) {
    match &text.content {
        mod_api::text::TextContent::Literal(s) => out.push_str(s),
        mod_api::text::TextContent::Translatable { key, fallback, .. } => {
            out.push_str(fallback.as_deref().unwrap_or(key));
        }
        _ => {}
    }
    for child in &text.children {
        collect_text(child, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_count_rounds_up() {
        assert_eq!(state::page_count(0), 1);
        assert_eq!(state::page_count(8), 1);
        assert_eq!(state::page_count(9), 2);
    }

    #[test]
    fn body_plain_strips_html() {
        let plain = util::body_to_plain("<p>Hello <b>world</b></p><p>Second line</p>");
        assert!(plain.contains("Hello world"));
        assert!(plain.contains("Second line"));
        assert!(!plain.contains('<'));
    }

    #[test]
    fn filenames_are_validated() {
        assert!(util::safe_filename("pack.zip").is_ok());
        assert!(util::safe_filename("../evil.zip").is_err());
        assert!(util::safe_filename("a/b.zip").is_err());
    }

    #[test]
    fn only_modrinth_cdn_is_allowed() {
        assert!(util::allowed_modrinth_host(
            "https://cdn.modrinth.com/data/x/versions/y/file.zip"
        ));
        assert!(!util::allowed_modrinth_host(
            "https://evil.example.com/file.zip"
        ));
        assert!(!util::allowed_modrinth_host(
            "http://cdn.modrinth.com/file.zip"
        ));
    }
}
