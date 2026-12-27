use apex_ai::{
    config::AppConfig,
    provider::{AiClient, ChatMessage},
    storage::{Conversation, ConversationStore},
};
use gtk::prelude::*;
use gtk::{
    gdk, Application, ApplicationWindow, Box as GtkBox, Button, ComboBoxText, Entry, Label,
    ListBox, ListBoxRow, Orientation, ScrolledWindow, Separator,
};
use glib::MainContext;
use std::{
    cell::RefCell,
    rc::Rc,
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const APP_ID: &str = "dev.apexai.Desktop";

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let smoke_test = args.iter().any(|argument| argument == "--smoke-test");
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(move |app| {
        build_ui(app);
        if smoke_test {
            let app = app.clone();
            glib::timeout_add_local_once(Duration::from_millis(750), move || {
                app.quit();
                std::process::exit(0);
            });
        }
    });
    let program = args.first().map(String::as_str).unwrap_or("apex-ai");
    app.run_with_args(&[program]);
}

fn build_ui(app: &Application) {
    load_css();
    let initial_config = AppConfig::load().unwrap_or_default();

    let (store, mut saved_conversations, history_load_error) =
        match ConversationStore::default_path().map(ConversationStore::new) {
            Ok(store) => match store.load() {
                Ok(conversations) => (Some(store), conversations, None),
                Err(error) => (None, Vec::new(), Some(error.to_string())),
            },
            Err(error) => (None, Vec::new(), Some(error.to_string())),
        };
    saved_conversations.sort_by_key(|item| std::cmp::Reverse(item.updated_unix));
    let current_conversation = saved_conversations.first().cloned();

    let window = ApplicationWindow::builder()
        .application(app)
        .title("APEX AI")
        .default_width(1120)
        .default_height(760)
        .build();

    let shell = GtkBox::new(Orientation::Horizontal, 0);
    shell.add_css_class("app-shell");

    let sidebar = GtkBox::new(Orientation::Vertical, 12);
    sidebar.set_width_request(245);
    sidebar.add_css_class("sidebar");
    sidebar.set_margin_top(18);
    sidebar.set_margin_bottom(18);
    sidebar.set_margin_start(16);
    sidebar.set_margin_end(12);

    let brand = Label::new(None);
    brand.set_markup("<span size='x-large' weight='bold'>APEX <span foreground='#ff424f'>AI</span></span>");
    brand.set_halign(gtk::Align::Start);
    brand.set_margin_bottom(18);
    sidebar.append(&brand);

    let new_chat = Button::with_label("+   New conversation");
    new_chat.add_css_class("accent-button");
    sidebar.append(&new_chat);

    let history_title = Label::new(Some("RECENT"));
    history_title.add_css_class("eyebrow");
    history_title.set_halign(gtk::Align::Start);
    history_title.set_margin_top(18);
    sidebar.append(&history_title);

    let history_list = ListBox::new();
    history_list.add_css_class("history-list");
    for saved in &saved_conversations {
        let row = ListBoxRow::new();
        let label = Label::new(Some(&saved.title));
        label.set_halign(gtk::Align::Start);
        label.set_margin_top(10);
        label.set_margin_bottom(10);
        label.set_margin_start(12);
        row.set_child(Some(&label));
        history_list.append(&row);
    }
    sidebar.append(&history_list);

    let sidebar_spacer = GtkBox::new(Orientation::Vertical, 0);
    sidebar_spacer.set_vexpand(true);
    sidebar.append(&sidebar_spacer);

    let settings = Button::with_label("⚙   Settings");
    settings.add_css_class("quiet-button");
    settings.set_tooltip_text(Some("Configure your AI provider and model"));
    sidebar.append(&settings);
    shell.append(&sidebar);

    let main = GtkBox::new(Orientation::Vertical, 0);
    main.add_css_class("main-panel");
    main.set_hexpand(true);

    let topbar = GtkBox::new(Orientation::Horizontal, 12);
    topbar.add_css_class("topbar");
    topbar.set_margin_top(18);
    topbar.set_margin_bottom(18);
    topbar.set_margin_start(26);
    topbar.set_margin_end(26);

    let status = Label::new(Some("●  Assistant · Local model"));
    status.add_css_class("status-label");
    status.set_halign(gtk::Align::Start);
    topbar.append(&status);

    let top_spacer = GtkBox::new(Orientation::Horizontal, 0);
    top_spacer.set_hexpand(true);
    topbar.append(&top_spacer);

    let model_button = Button::with_label(&format!("{}  ▾", initial_config.model));
    model_button.add_css_class("quiet-button");
    model_button.set_tooltip_text(Some("Click to change the configured model or provider URL"));
    topbar.append(&model_button);

    main.append(&topbar);
    main.append(&Separator::new(Orientation::Horizontal));

    let conversation_scroll = ScrolledWindow::builder()
        .hexpand(true)
        .vexpand(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .build();

    let conversation = GtkBox::new(Orientation::Vertical, 18);
    if let Some(error) = history_load_error.as_deref() {
        append_error(
            &conversation,
            &format!("Local history could not be loaded. Existing history will not be overwritten. {error}"),
        );
    }
    conversation.set_margin_top(34);
    conversation.set_margin_bottom(28);
    conversation.set_margin_start(48);
    conversation.set_margin_end(48);

    let welcome = GtkBox::new(Orientation::Vertical, 10);
    welcome.set_valign(gtk::Align::Center);
    welcome.set_halign(gtk::Align::Center);
    welcome.set_vexpand(true);

    let orb = Label::new(Some("✦"));
    orb.add_css_class("orb");
    welcome.append(&orb);

    let heading = Label::new(None);
    heading.set_markup("<span size='xx-large' weight='bold'>What can I help with?</span>");
    welcome.append(&heading);

    let subtitle = Label::new(Some("Your conversations stay on this device."));
    subtitle.add_css_class("muted");
    welcome.append(&subtitle);

    conversation.append(&welcome);
    if let Some(saved) = current_conversation.as_ref() {
        welcome.set_visible(false);
        for message in &saved.messages {
            append_message(&conversation, &message.content, message.role == "user");
        }
    }
    conversation_scroll.set_child(Some(&conversation));
    main.append(&conversation_scroll);

    let composer_outer = GtkBox::new(Orientation::Vertical, 0);
    composer_outer.add_css_class("composer-area");
    composer_outer.set_margin_start(48);
    composer_outer.set_margin_end(48);
    composer_outer.set_margin_bottom(28);

    let composer = GtkBox::new(Orientation::Horizontal, 10);
    composer.add_css_class("composer");

    let prompt = Entry::new();
    prompt.set_hexpand(true);
    prompt.set_placeholder_text(Some("Message APEX AI…"));
    prompt.add_css_class("prompt-entry");

    let send = Button::with_label("↑");
    send.add_css_class("send-button");
    send.set_tooltip_text(Some("Send message"));

    composer.append(&prompt);
    composer.append(&send);
    composer_outer.append(&composer);

    let hint = Label::new(Some("AI responses can be inaccurate. Check important information."));
    hint.add_css_class("disclaimer");
    hint.set_margin_top(9);
    composer_outer.append(&hint);
    main.append(&composer_outer);
    shell.append(&main);

    let messages: Rc<RefCell<Vec<ChatMessage>>> = Rc::new(RefCell::new(
        current_conversation
            .as_ref()
            .map(|saved| saved.messages.clone())
            .unwrap_or_default(),
    ));
    let current_id = Rc::new(RefCell::new(
        current_conversation
            .as_ref()
            .map(|saved| saved.id.clone())
            .unwrap_or_else(new_conversation_id),
    ));
    let current_title = Rc::new(RefCell::new(
        current_conversation
            .as_ref()
            .map(|saved| saved.title.clone())
            .unwrap_or_else(|| "New conversation".into()),
    ));
    let saved_state = Rc::new(RefCell::new(saved_conversations));
    let conversation_for_send = conversation.clone();
    let prompt_for_send = prompt.clone();
    let welcome_for_send = welcome.clone();
    let status_for_send = status.clone();
    let send_for_send = send.clone();
    let messages_for_send = Rc::clone(&messages);
    let store_for_send = store.clone();
    let saved_for_send = Rc::clone(&saved_state);
    let id_for_send = Rc::clone(&current_id);
    let title_for_send = Rc::clone(&current_title);
    let history_list_for_send = history_list.clone();
    let scroll_for_send = conversation_scroll.clone();
    let new_chat_for_send = new_chat.clone();

    let send_message: Rc<dyn Fn()> = Rc::new(move || {
        let text = prompt_for_send.text().trim().to_string();
        if text.is_empty() || !send_for_send.is_sensitive() {
            return;
        }

        welcome_for_send.set_visible(false);
        append_message(&conversation_for_send, &text, true);
        scroll_to_bottom(&scroll_for_send);
        prompt_for_send.set_text("");

        if title_for_send.borrow().as_str() == "New conversation" {
            *title_for_send.borrow_mut() = text.chars().take(48).collect();
        }

        let mut history = messages_for_send.borrow_mut();
        history.push(ChatMessage::user(text));
        let request_history = history.clone();
        drop(history);
        let active_id = id_for_send.borrow().clone();
        let active_title = title_for_send.borrow().clone();
        let is_new_conversation = !saved_for_send
            .borrow()
            .iter()
            .any(|saved| saved.id == active_id);
        if is_new_conversation {
            let row = ListBoxRow::new();
            let label = Label::new(Some(&active_title));
            label.set_halign(gtk::Align::Start);
            label.set_margin_top(10);
            label.set_margin_bottom(10);
            label.set_margin_start(12);
            row.set_child(Some(&label));
            history_list_for_send.append(&row);
        }
        if let Err(error) = persist_conversation(
            &store_for_send,
            &saved_for_send,
            &active_id,
            &active_title,
            &request_history,
        ) {
            append_error(&conversation_for_send, &format!("Could not save local history: {error}"));
        }

        let config = match AppConfig::load() {
            Ok(config) => config,
            Err(error) => {
                append_error(&conversation_for_send, &format!("Could not load settings: {error}"));
                return;
            }
        };

        if let Err(error) = config.validate() {
            append_error(&conversation_for_send, &format!("Settings error: {error}"));
            return;
        }

        let client = match AiClient::new(config) {
            Ok(client) => client,
            Err(error) => {
                append_error(&conversation_for_send, &format!("Could not initialize AI provider: {error}"));
                return;
            }
        };

        status_for_send.set_text("●  Assistant · Thinking…");
        send_for_send.set_sensitive(false);
        new_chat_for_send.set_sensitive(false);
        history_list_for_send.set_sensitive(false);

        let (sender, receiver) = async_channel::bounded::<Result<String, String>>(1);
        thread::spawn(move || {
            let result = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|error| format!("Could not start network runtime: {error}"))
                .and_then(|runtime| {
                    runtime.block_on(client.send(&request_history))
                        .map_err(|error| error.to_string())
                });
            let _ = sender.send_blocking(result);
        });

        let conversation_for_reply = conversation_for_send.clone();
        let status_for_reply = status_for_send.clone();
        let send_for_reply = send_for_send.clone();
        let messages_for_reply = Rc::clone(&messages_for_send);
        let store_for_reply = store_for_send.clone();
        let saved_for_reply = Rc::clone(&saved_for_send);
        let id_for_reply = Rc::clone(&id_for_send);
        let title_for_reply = Rc::clone(&title_for_send);
        let new_chat_for_reply = new_chat_for_send.clone();
        let history_list_for_reply = history_list_for_send.clone();
        let scroll_for_reply = scroll_for_send.clone();
        MainContext::default().spawn_local(async move {
            match receiver.recv().await {
                Ok(Ok(answer)) => {
                    append_message(&conversation_for_reply, &answer, false);
                    scroll_to_bottom(&scroll_for_reply);
                    messages_for_reply
                        .borrow_mut()
                        .push(ChatMessage::assistant(answer));
                    let snapshot = messages_for_reply.borrow().clone();
                    if let Err(error) = persist_conversation(
                        &store_for_reply,
                        &saved_for_reply,
                        &id_for_reply.borrow(),
                        &title_for_reply.borrow(),
                        &snapshot,
                    ) {
                        append_error(
                            &conversation_for_reply,
                            &format!("Could not save local history: {error}"),
                        );
                    }
                    status_for_reply.set_text("●  Assistant · Connected");
                }
                Ok(Err(error)) => {
                    append_error(&conversation_for_reply, &format!("Request failed: {error}"));
                    status_for_reply.set_text("●  Assistant · Connection error");
                }
                Err(_) => {
                    append_error(&conversation_for_reply, "The request worker stopped unexpectedly.");
                    status_for_reply.set_text("●  Assistant · Connection error");
                }
            }
            send_for_reply.set_sensitive(true);
            new_chat_for_reply.set_sensitive(true);
            history_list_for_reply.set_sensitive(true);
        });
    });

    let send_click = Rc::clone(&send_message);
    send.connect_clicked(move |_| send_click());

    let send_enter = Rc::clone(&send_message);
    prompt.connect_activate(move |_| send_enter());

    let conversation_for_new = conversation.clone();
    let welcome_for_new = welcome.clone();
    let messages_for_new = Rc::clone(&messages);
    let prompt_for_new = prompt.clone();
    let send_for_new = send.clone();
    let status_for_new = status.clone();
    let id_for_new = Rc::clone(&current_id);
    let title_for_new = Rc::clone(&current_title);
    new_chat.connect_clicked(move |_| {
        while let Some(child) = conversation_for_new.first_child() {
            conversation_for_new.remove(&child);
        }
        conversation_for_new.append(&welcome_for_new);
        welcome_for_new.set_visible(true);
        messages_for_new.borrow_mut().clear();
        *id_for_new.borrow_mut() = new_conversation_id();
        *title_for_new.borrow_mut() = "New conversation".into();
        prompt_for_new.set_text("");
        send_for_new.set_sensitive(true);
        status_for_new.set_text("●  Assistant · Ready");
    });

    let history_messages = Rc::clone(&messages);
    let history_saved = Rc::clone(&saved_state);
    let history_id = Rc::clone(&current_id);
    let history_title = Rc::clone(&current_title);
    let history_conversation = conversation.clone();
    let history_welcome = welcome.clone();
    let history_prompt = prompt.clone();
    let history_send = send.clone();
    let history_status = status.clone();
    let history_scroll = conversation_scroll.clone();
    history_list.connect_row_activated(move |_, row| {
        let index = row.index();
        if index < 0 {
            return;
        }
        let selected = history_saved.borrow().get(index as usize).cloned();
        if let Some(saved) = selected {
            while let Some(child) = history_conversation.first_child() {
                history_conversation.remove(&child);
            }
            history_welcome.set_visible(false);
            for message in &saved.messages {
                append_message(
                    &history_conversation,
                    &message.content,
                    message.role == "user",
                );
            }
            scroll_to_bottom(&history_scroll);
            history_messages.replace(saved.messages.clone());
            *history_id.borrow_mut() = saved.id;
            *history_title.borrow_mut() = saved.title;
            history_prompt.set_text("");
            history_send.set_sensitive(true);
            history_status.set_text("●  Assistant · Conversation loaded");
        }
    });

    let app_for_settings = app.clone();
    let model_button_for_settings = model_button.clone();
    settings.connect_clicked(move |_| {
        let config = AppConfig::load().unwrap_or_default();
        let settings_window = ApplicationWindow::builder()
            .application(&app_for_settings)
            .title("APEX AI · Settings")
            .default_width(520)
            .default_height(560)
            .modal(true)
            .build();

        let content = GtkBox::new(Orientation::Vertical, 10);
        content.set_margin_top(24);
        content.set_margin_bottom(24);
        content.set_margin_start(26);
        content.set_margin_end(26);

        let title = Label::new(Some("Model connection"));
        title.set_halign(gtk::Align::Start);
        title.add_css_class("settings-title");
        content.append(&title);

        let endpoint_label = Label::new(Some("API base URL"));
        endpoint_label.set_halign(gtk::Align::Start);
        content.append(&endpoint_label);
        let endpoint = Entry::new();
        endpoint.set_text(&config.api_base_url);
        content.append(&endpoint);

        let key_label = Label::new(Some("Optional API-key environment variable"));
        key_label.set_halign(gtk::Align::Start);
        content.append(&key_label);
        let key_env = Entry::new();
        key_env.set_text(&config.api_key_env);
        content.append(&key_env);

        let model_label = Label::new(Some("Model name"));
        model_label.set_halign(gtk::Align::Start);
        content.append(&model_label);
        let model = Entry::new();
        model.set_text(&config.model);
        content.append(&model);

        let model_dropdown = ComboBoxText::new();
        model_dropdown.set_hexpand(true);
        model_dropdown.append_text("Select a discovered model…");
        model_dropdown.set_active(Some(0));
        content.append(&model_dropdown);

        let discover_button = Button::with_label("Find available local models");
        discover_button.set_halign(gtk::Align::Start);
        content.append(&discover_button);

        let discovery_status = Label::new(Some("Connect to your local model server to discover installed models."));
        discovery_status.set_wrap(true);
        discovery_status.set_halign(gtk::Align::Start);
        discovery_status.add_css_class("muted");
        content.append(&discovery_status);

        let model_for_dropdown = model.clone();
        model_dropdown.connect_changed(move |dropdown| {
            if let Some(selected) = dropdown.active_text() {
                if selected.as_str() != "Select a discovered model…" && selected.as_str() != "No models found" {
                    model_for_dropdown.set_text(selected.as_str());
                }
            }
        });

        let endpoint_for_discovery = endpoint.clone();
        let key_env_for_discovery = key_env.clone();
        let dropdown_for_discovery = model_dropdown.clone();
        let discovery_status_for_request = discovery_status.clone();
        discover_button.connect_clicked(move |_| {
            let mut discovery_config = AppConfig::load().unwrap_or_default();
            discovery_config.api_base_url = endpoint_for_discovery.text().trim().to_string();
            discovery_config.api_key_env = key_env_for_discovery.text().trim().to_string();
            let client = match AiClient::new(discovery_config) {
                Ok(client) => client,
                Err(error) => {
                    discovery_status_for_request.set_text(&format!("Invalid settings: {error}"));
                    return;
                }
            };

            discovery_status_for_request.set_text("Checking the server for available models…");
            let (sender, receiver) = async_channel::bounded::<Result<Vec<String>, String>>(1);
            thread::spawn(move || {
                let result = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .map_err(|error| format!("Could not start network runtime: {error}"))
                    .and_then(|runtime| {
                        runtime.block_on(client.list_models()).map_err(|error| error.to_string())
                    });
                let _ = sender.send_blocking(result);
            });

            let dropdown_for_result = dropdown_for_discovery.clone();
            let status_for_result = discovery_status_for_request.clone();
            MainContext::default().spawn_local(async move {
                match receiver.recv().await {
                    Ok(Ok(models)) => {
                        dropdown_for_result.remove_all();
                        if models.is_empty() {
                            dropdown_for_result.append_text("No models found");
                            dropdown_for_result.set_active(Some(0));
                            status_for_result.set_text("The server is online, but it returned no available models.");
                        } else {
                            for name in &models {
                                dropdown_for_result.append_text(name);
                            }
                            dropdown_for_result.set_active(Some(0));
                            status_for_result.set_text(&format!("Found {} model(s). Select one from the list.", models.len()));
                        }
                    }
                    Ok(Err(error)) => status_for_result.set_text(&format!("Model discovery failed: {error}")),
                    Err(_) => status_for_result.set_text("Model discovery stopped unexpectedly."),
                }
            });
        });

        let note = Label::new(Some(
            "Default: local Ollama-compatible server at 127.0.0.1:11434. API keys are never saved in this settings file.",
        ));
        note.set_wrap(true);
        note.add_css_class("muted");
        note.set_halign(gtk::Align::Start);
        content.append(&note);

        let save_status = Label::new(Some("Changes apply to the next message."));
        save_status.set_halign(gtk::Align::Start);
        save_status.add_css_class("muted");
        content.append(&save_status);

        let save_button = Button::with_label("Save settings");
        save_button.add_css_class("accent-button");
        save_button.set_halign(gtk::Align::End);
        content.append(&save_button);

        let endpoint_for_save = endpoint.clone();
        let model_for_save = model.clone();
        let key_env_for_save = key_env.clone();
        let status_for_save = save_status.clone();
        let model_button_for_save = model_button_for_settings.clone();
        save_button.connect_clicked(move |_| {
            let mut updated = match AppConfig::load() {
                Ok(config) => config,
                Err(error) => {
                    status_for_save.set_text(&format!("Could not load existing settings; refusing to overwrite them: {error}"));
                    return;
                }
            };
            updated.api_base_url = endpoint_for_save.text().trim().to_string();
            updated.model = model_for_save.text().trim().to_string();
            updated.api_key_env = key_env_for_save.text().trim().to_string();

            match updated.validate() {
                Ok(()) => match updated.save() {
                    Ok(()) => {
                        status_for_save.set_text("Saved. The next message will use these settings.");
                        model_button_for_save.set_label(&format!("{}  ▾", updated.model));
                    },
                    Err(error) => status_for_save.set_text(&format!("Could not save settings: {error}")),
                },
                Err(error) => status_for_save.set_text(&format!("Invalid settings: {error}")),
            }
        });

        settings_window.set_child(Some(&content));
        settings_window.present();
    });

    let settings_for_model = settings.clone();
    model_button.connect_clicked(move |_| settings_for_model.emit_clicked());

    window.set_child(Some(&shell));
    window.present();

    status.set_text("●  Assistant · Checking local model server…");
    match AppConfig::load() {
        Ok(config) => match AiClient::new(config) {
            Ok(client) => {
                let (sender, receiver) = async_channel::bounded::<Result<(), String>>(1);
                thread::spawn(move || {
                    let result = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .map_err(|error| format!("Could not start network runtime: {error}"))
                        .and_then(|runtime| {
                            runtime
                                .block_on(client.check_connection())
                                .map_err(|error| error.to_string())
                        });
                    let _ = sender.send_blocking(result);
                });

                let status_for_check = status.clone();
                MainContext::default().spawn_local(async move {
                    match receiver.recv().await {
                        Ok(Ok(())) => {
                            status_for_check.set_text("●  Assistant · Model server online");
                            status_for_check.set_tooltip_text(Some("The configured AI endpoint responded successfully."));
                        }
                        Ok(Err(error)) => {
                            status_for_check.set_text("●  Assistant · Model server offline");
                            status_for_check.set_tooltip_text(Some(&error));
                        }
                        Err(_) => {
                            status_for_check.set_text("●  Assistant · Connection check failed");
                        }
                    }
                });
            }
            Err(error) => {
                status.set_text("●  Assistant · Invalid settings");
                status.set_tooltip_text(Some(&error.to_string()));
            }
        },
        Err(error) => {
            status.set_text("●  Assistant · Settings error");
            status.set_tooltip_text(Some(&error.to_string()));
        }
    }
}

fn new_conversation_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!("conversation-{nanos}")
}

fn persist_conversation(
    store: &Option<ConversationStore>,
    saved: &Rc<RefCell<Vec<Conversation>>>,
    id: &str,
    title: &str,
    messages: &[ChatMessage],
) -> Result<(), String> {
    let store = store
        .as_ref()
        .ok_or_else(|| "Conversation history is unavailable; refusing to overwrite existing data".to_string())?;
    if messages.is_empty() {
        return Ok(());
    }

    let updated_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let conversation = Conversation {
        id: id.to_owned(),
        title: title.to_owned(),
        updated_unix,
        messages: messages.to_vec(),
    };

    let mut all = saved.borrow_mut();
    if let Some(existing) = all.iter_mut().find(|item| item.id == id) {
        *existing = conversation;
    } else {
        all.push(conversation);
    }
    store.save(&all).map_err(|error| error.to_string())
}

fn scroll_to_bottom(scroll: &ScrolledWindow) {
    let adjustment = scroll.vadjustment();
    glib::idle_add_local_once(move || {
        let bottom = (adjustment.upper() - adjustment.page_size()).max(adjustment.lower());
        adjustment.set_value(bottom);
    });
}

fn append_message(conversation: &GtkBox, text: &str, is_user: bool) {
    let bubble = GtkBox::new(Orientation::Vertical, 4);
    bubble.add_css_class(if is_user { "message-user" } else { "message-assistant" });
    bubble.set_halign(if is_user { gtk::Align::End } else { gtk::Align::Start });
    bubble.set_margin_start(if is_user { 80 } else { 0 });
    bubble.set_margin_end(if is_user { 0 } else { 80 });

    let label = Label::new(Some(text));
    label.set_wrap(true);
    label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    label.set_xalign(0.0);
    label.set_selectable(true);
    bubble.append(&label);
    conversation.append(&bubble);
}

fn append_error(conversation: &GtkBox, text: &str) {
    let label = Label::new(Some(text));
    label.set_wrap(true);
    label.set_xalign(0.0);
    label.add_css_class("error-message");
    label.set_halign(gtk::Align::Start);
    label.set_margin_end(80);
    conversation.append(&label);
}

fn load_css() {
    let provider = gtk::CssProvider::new();
    provider.load_from_data(
        "
        * { font-family: 'Inter', 'Cantarell', sans-serif; }
        window, .app-shell { background: #0b0d12; color: #edf0f6; }
        .sidebar {
            background: rgba(23, 26, 35, 0.92);
            border: 1px solid #292d39;
            border-radius: 18px;
        }
        .main-panel { background: #0b0d12; }
        .topbar { min-height: 34px; }
        .status-label { color: #b7c0ce; }
        .eyebrow { color: #858b9b; font-size: 10px; font-weight: 700; letter-spacing: 1.5px; }
        .muted, .disclaimer { color: #858b9b; }
        .disclaimer { font-size: 10px; }
        button {
            color: #edf0f6;
            background: #202430;
            border: 1px solid #343a49;
            border-radius: 10px;
            padding: 9px 13px;
        }
        button:hover { background: #2a3040; }
        button:disabled { opacity: 0.55; }
        .accent-button, .send-button {
            background: #e83c4b;
            color: white;
            border: 1px solid #ff5965;
            font-weight: 700;
        }
        .accent-button:hover, .send-button:hover { background: #fa4b59; }
        .quiet-button { background: transparent; border-color: transparent; }
        .history-list { background: transparent; }
        .history-list row { background: #292e3b; border-radius: 9px; }
        .orb {
            color: #ff5965;
            font-size: 48px;
            padding: 18px;
            background: #21171e;
            border: 1px solid #62303b;
            border-radius: 999px;
        }
        .composer-area { padding-top: 14px; }
        .composer {
            background: #171b25;
            border: 1px solid #343a49;
            border-radius: 16px;
            padding: 8px;
        }
        .prompt-entry, .prompt-entry text {
            background: transparent;
            color: #edf0f6;
            border: none;
            box-shadow: none;
            padding: 8px;
        }
        .message-user {
            background: #282d3a;
            border: 1px solid #3b4151;
            border-radius: 16px 16px 4px 16px;
            padding: 13px 16px;
        }
        .message-assistant {
            background: #141923;
            border: 1px solid #252c3a;
            border-radius: 4px 16px 16px 16px;
            padding: 13px 16px;
        }
        .error-message { color: #ff7b84; padding: 8px 2px; }
        .settings-title { font-size: 20px; font-weight: 700; }
        "
    );

    if let Some(display) = gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}
