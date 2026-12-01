use std::collections::HashMap;
use std::collections::VecDeque;
use std::error::Error;
use std::hash::{DefaultHasher, Hash, Hasher};

use tao::event_loop::EventLoopProxy;
use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::TypedEventHandler;
use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
use windows::core::HSTRING;

use crate::{APP_USER_MODEL_ID, UserEvent};

const GROUP: &str = "whatsapp";
const MAX_TOASTS: usize = 50;
const MAX_TITLE_CHARS: usize = 200;
const MAX_BODY_CHARS: usize = 1000;

struct Shown {
    _toast: ToastNotification,
    nonce: String,
    id: u64,
}

pub struct Toasts {
    proxy: EventLoopProxy<UserEvent>,
    shown: HashMap<String, Shown>,
    order: VecDeque<String>,
}

impl Toasts {
    pub fn new(proxy: EventLoopProxy<UserEvent>) -> Self {
        Self {
            proxy,
            shown: HashMap::new(),
            order: VecDeque::new(),
        }
    }

    pub fn show(&mut self, id: u64, nonce: &str, tag: &str, title: &str, body: &str) {
        let key = toast_key(id, nonce, tag);
        match self.build(id, nonce, &key, title, body) {
            Ok(toast) => {
                self.remember(
                    key,
                    Shown {
                        _toast: toast,
                        nonce: nonce.to_owned(),
                        id,
                    },
                );
            }
            Err(error) => eprintln!("Cannot show the toast: {error}"),
        }
    }

    pub fn close(&mut self, id: u64, nonce: &str, tag: &str) {
        let key = toast_key(id, nonce, tag);
        let is_owner = self
            .shown
            .get(&key)
            .is_some_and(|shown| shown.id == id && shown.nonce == nonce);
        if !is_owner {
            return;
        }
        self.shown.remove(&key);
        self.order.retain(|queued| *queued != key);
        if let Err(error) = remove_from_history(&key) {
            eprintln!("Cannot remove the toast: {error}");
        }
    }

    fn build(
        &self,
        id: u64,
        nonce: &str,
        key: &str,
        title: &str,
        body: &str,
    ) -> Result<ToastNotification, Box<dyn Error>> {
        let toast = ToastNotification::CreateToastNotification(&toast_xml(title, body)?)?;
        toast.SetTag(&HSTRING::from(key))?;
        toast.SetGroup(&HSTRING::from(GROUP))?;
        let proxy = self.proxy.clone();
        let nonce = nonce.to_owned();
        toast.Activated(&TypedEventHandler::new(move |_, _| {
            let _ = proxy.send_event(UserEvent::ToastClicked(id, nonce.clone()));
            Ok(())
        }))?;
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_USER_MODEL_ID))?
            .Show(&toast)?;
        Ok(toast)
    }

    fn remember(&mut self, key: String, shown: Shown) {
        if self.shown.insert(key.clone(), shown).is_some() {
            self.order.retain(|queued| *queued != key);
        }
        self.order.push_back(key);
        if self.order.len() > MAX_TOASTS
            && let Some(oldest) = self.order.pop_front()
        {
            self.shown.remove(&oldest);
        }
    }
}

fn toast_key(id: u64, nonce: &str, tag: &str) -> String {
    let mut hasher = DefaultHasher::new();
    if tag.is_empty() {
        (nonce, id).hash(&mut hasher);
    } else {
        tag.hash(&mut hasher);
    }
    format!("{:016x}", hasher.finish())
}

fn remove_from_history(key: &str) -> windows::core::Result<()> {
    ToastNotificationManager::History()?.RemoveGroupedTagWithId(
        &HSTRING::from(key),
        &HSTRING::from(GROUP),
        &HSTRING::from(APP_USER_MODEL_ID),
    )
}

fn toast_xml(title: &str, body: &str) -> windows::core::Result<XmlDocument> {
    let document = XmlDocument::new()?;
    document.LoadXml(&HSTRING::from(
        r#"<toast><visual><binding template="ToastGeneric"><text/><text/></binding></visual></toast>"#,
    ))?;
    let texts = document.GetElementsByTagName(&HSTRING::from("text"))?;
    for (index, value) in [(title, MAX_TITLE_CHARS), (body, MAX_BODY_CHARS)]
        .into_iter()
        .enumerate()
    {
        let text = document.CreateTextNode(&HSTRING::from(xml_safe(value.0, value.1)))?;
        texts.Item(index as u32)?.AppendChild(&text)?;
    }
    Ok(document)
}

fn xml_safe(text: &str, max_chars: usize) -> String {
    text.chars()
        .filter(|c| {
            matches!(c, '\t' | '\n' | '\r') || (*c >= ' ' && !matches!(*c, '\u{FFFE}' | '\u{FFFF}'))
        })
        .take(max_chars)
        .collect()
}
