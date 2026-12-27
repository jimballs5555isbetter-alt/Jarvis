use apex_ai::{
    config::AppConfig,
    provider::{AiClient, ChatMessage},
};
use gtk::prelude::*;
use gtk::{
    gdk, Application, ApplicationWindow, Box as GtkBox, Button, Entry, Label,
    ListBox, ListBoxRow, Orientation, ScrolledWindow, Separator,
};
use glib::MainContext;
use std::{cell::RefCell, rc::Rc, thread};

const APP_ID: &str = "dev.apexai.Desktop";

fn main() {
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(build_ui);
    app.run();
}

fn build_ui(app: &Application) {
    load_css();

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
    let empty_row = ListBoxRow::new();
    let empty_label = Label::new(Some("No saved conversations yet"));
    empty_label.set_halign(gtk::Align::Start);
    empty_label.set_margin_top(10);
    empty_label.set_margin_bottom(10);
    empty_label.set_margin_start(12);
    empty_row.set_child(Some(&empty_label));
    history_list.append(&empty_row);
    sidebar.append(&history_list);

    let sidebar_spacer = GtkBox::new(Orientation::Vertical, 0);
    sidebar_spacer.set_vexpand(true);
    sidebar.append(&sidebar_spacer);

    let settings = Button::with_label("⚙   Settings");
    settings.add_css_class("quiet-button");
    settings.set_tooltip_text(Some("Provider settings are configured in config.json for now"));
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

    let model_button = Button::with_label("Local model  ▾");
    model_button.add_css_class("quiet-button");
    model_button.set_tooltip_text(Some("Local Ollama-compatible endpoint and model are configured in ~/.config/apex-ai/config.json"));
    topbar.append(&model_button);

    main.append(&topbar);
    main.append(&Separator::new(Orientation::Horizontal));

    let conversation_scroll = ScrolledWindow::builder()
        .hexpand(true)
        .vexpand(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .build();

    let conversation = GtkBox::new(Orientation::Vertical, 18);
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

    let messages: Rc<RefCell<Vec<ChatMessage>>> = Rc::new(RefCell::new(Vec::new()));
    let conversation_for_send = conversation.clone();
    let prompt_for_send = prompt.clone();
    let welcome_for_send = welcome.clone();
    let status_for_send = status.clone();
    let send_for_send = send.clone();
    let messages_for_send = Rc::clone(&messages);

    let send_message: Rc<dyn Fn()> = Rc::new(move || {
        let text = prompt_for_send.text().trim().to_string();
        if text.is_empty() || !send_for_send.is_sensitive() {
            return;
        }

        welcome_for_send.set_visible(false);
        append_message(&conversation_for_send, &text, true);
        prompt_for_send.set_text("");

        let mut history = messages_for_send.borrow_mut();
        history.push(ChatMessage::user(text));
        let request_history = history.clone();
        drop(history);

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
        MainContext::default().spawn_local(async move {
            match receiver.recv().await {
                Ok(Ok(answer)) => {
                    append_message(&conversation_for_reply, &answer, false);
                    messages_for_reply.borrow_mut().push(ChatMessage::assistant(answer));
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
    new_chat.connect_clicked(move |_| {
        while let Some(child) = conversation_for_new.first_child() {
            conversation_for_new.remove(&child);
        }
        conversation_for_new.append(&welcome_for_new);
        welcome_for_new.set_visible(true);
        messages_for_new.borrow_mut().clear();
        prompt_for_new.set_text("");
        send_for_new.set_sensitive(true);
        status_for_new.set_text("●  Assistant · Ready");
    });

    let app_for_settings = app.clone();
    settings.connect_clicked(move |_| {
        let config = AppConfig::load().unwrap_or_default();
        let settings_window = ApplicationWindow::builder()
            .application(&app_for_settings)
            .title("APEX AI · Settings")
            .default_width(520)
            .default_height(430)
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

        let model_label = Label::new(Some("Model name"));
        model_label.set_halign(gtk::Align::Start);
        content.append(&model_label);
        let model = Entry::new();
        model.set_text(&config.model);
        content.append(&model);

        let key_label = Label::new(Some("Optional API-key environment variable"));
        key_label.set_halign(gtk::Align::Start);
        content.append(&key_label);
        let key_env = Entry::new();
        key_env.set_text(&config.api_key_env);
        content.append(&key_env);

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
        save_button.connect_clicked(move |_| {
            let mut updated = AppConfig::load().unwrap_or_default();
            updated.api_base_url = endpoint_for_save.text().trim().to_string();
            updated.model = model_for_save.text().trim().to_string();
            updated.api_key_env = key_env_for_save.text().trim().to_string();

            match updated.validate() {
                Ok(()) => match updated.save() {
                    Ok(()) => status_for_save.set_text("Saved. The next message will use these settings."),
                    Err(error) => status_for_save.set_text(&format!("Could not save settings: {error}")),
                },
                Err(error) => status_for_save.set_text(&format!("Invalid settings: {error}")),
            }
        });

        settings_window.set_child(Some(&content));
        settings_window.present();
    });

    window.set_child(Some(&shell));
    window.present();

    match AppConfig::load() {
        Ok(config) if config.validate().is_ok() => {
            status.set_text("●  Assistant · Local endpoint ready");
        }
        Ok(_) => status.set_text("●  Assistant · Invalid settings"),
        Err(_) => status.set_text("●  Assistant · Settings error"),
    }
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
