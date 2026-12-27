use gtk::prelude::*;
use gtk::{
    gdk, Application, ApplicationWindow, Box as GtkBox, Button, Entry, Label,
    ListBox, ListBoxRow, Orientation, ScrolledWindow, Separator,
};
use std::rc::Rc;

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

    let history = ListBox::new();
    history.add_css_class("history-list");
    let first_row = ListBoxRow::new();
    let first_label = Label::new(Some("Getting started"));
    first_label.set_halign(gtk::Align::Start);
    first_label.set_margin_top(10);
    first_label.set_margin_bottom(10);
    first_label.set_margin_start(12);
    first_row.set_child(Some(&first_label));
    history.append(&first_row);
    sidebar.append(&history);

    let sidebar_spacer = GtkBox::new(Orientation::Vertical, 0);
    sidebar_spacer.set_vexpand(true);
    sidebar.append(&sidebar_spacer);

    let settings = Button::with_label("⚙   Settings");
    settings.add_css_class("quiet-button");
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

    let status = Label::new(None);
    status.set_markup("<span foreground='#56d6a0'>●</span>  <span weight='semibold'>Assistant</span>  <span foreground='#9297a5'>·  Not connected</span>");
    status.set_halign(gtk::Align::Start);
    topbar.append(&status);

    let top_spacer = GtkBox::new(Orientation::Horizontal, 0);
    top_spacer.set_hexpand(true);
    topbar.append(&top_spacer);

    let model_button = Button::with_label("Choose model  ▾");
    model_button.add_css_class("quiet-button");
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

    let subtitle = Label::new(Some("APEX AI is ready when you are."));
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

    let conversation_for_send = conversation.clone();
    let prompt_for_send = prompt.clone();
    let welcome_for_send = welcome.clone();

    let send_message: Rc<dyn Fn()> = Rc::new(move || {
        let text = prompt_for_send.text().trim().to_string();
        if text.is_empty() {
            return;
        }

        welcome_for_send.set_visible(false);

        let bubble = GtkBox::new(Orientation::Vertical, 4);
        bubble.add_css_class("message-user");
        bubble.set_halign(gtk::Align::End);
        bubble.set_margin_start(80);

        let label = Label::new(Some(&text));
        label.set_wrap(true);
        label.set_xalign(0.0);
        bubble.append(&label);
        conversation_for_send.append(&bubble);

        let placeholder = Label::new(Some(
            "AI connection is not configured yet. The chat interface is ready; cloud model support is the next milestone.",
        ));
        placeholder.set_wrap(true);
        placeholder.set_xalign(0.0);
        placeholder.add_css_class("assistant-placeholder");
        placeholder.set_halign(gtk::Align::Start);
        placeholder.set_margin_end(80);
        conversation_for_send.append(&placeholder);

        prompt_for_send.set_text("");
    });

    let send_click = Rc::clone(&send_message);
    send.connect_clicked(move |_| send_click());

    let send_enter = Rc::clone(&send_message);
    prompt.connect_activate(move |_| send_enter());

    new_chat.connect_clicked(move |_| {
        // Conversation management will be added with the history milestone.
    });

    window.set_child(Some(&shell));
    window.present();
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
        .assistant-placeholder { color: #aeb4c2; padding: 10px 2px; }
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
