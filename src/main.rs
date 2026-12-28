mod extractor;

use iced::advanced::subscription::{from_recipe, EventStream, Hasher, Recipe};
use iced::alignment::{Alignment, Horizontal, Vertical};
use iced::widget::{button, column, container, row, scrollable, text, Space};
use iced::futures::stream::{self, BoxStream};
use iced::{Color, Element, Length, Subscription, Task, Theme};

use extractor::{Extractor, ExtractionResult, ExtractionStatus};
use notify::Watcher;
use std::hash::Hasher as StdHasher;
use std::path::PathBuf;
use std::sync::{mpsc, Arc, Mutex};
use std::thread;

#[derive(Debug, Clone)]
enum Message {
    ToggleWatch,
    Tick,
    Clear,
}

struct Unzipper {
    watching: bool,
    history: Vec<ExtractionResult>,
    downloads_dir: PathBuf,
    status_text: String,
    rx: Arc<Mutex<mpsc::Receiver<ExtractionResult>>>,
    tx: mpsc::Sender<ExtractionResult>,
}

impl Unzipper {
    fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let downloads_dir = default_downloads_dir()?;
        let (tx, rx) = mpsc::channel();

        Ok(Self {
            watching: false,
            history: Vec::new(),
            downloads_dir,
            status_text: "Not watching".to_string(),
            rx: Arc::new(Mutex::new(rx)),
            tx,
        })
    }

    fn start_watching(&mut self) {
        let tx = self.tx.clone();
        let downloads_dir = self.downloads_dir.clone();

        thread::spawn(move || {
            let (w_tx, w_rx) = mpsc::channel();
            let mut watcher =
                notify::recommended_watcher(move |res: Result<notify::Event, notify::Error>| {
                    if let Ok(event) = res {
                        let _ = w_tx.send(event);
                    }
                })
                .expect("failed to create watcher");

            watcher
                .watch(&downloads_dir, notify::RecursiveMode::NonRecursive)
                .expect("failed to watch downloads dir");

            let extractor = Extractor;

            for event in w_rx {
                if let notify::EventKind::Create(_) = event.kind {
                    for path in event.paths {
                        if path.extension().map_or(false, |ext| ext == "zip") {
                            std::thread::sleep(std::time::Duration::from_millis(500));
                            let result = extractor.extract(&path);
                            match result {
                                Ok(r) => {
                                    let _ = tx.send(r);
                                }
                                Err(e) => {
                                    let _ = tx.send(ExtractionResult {
                                        archive: path.clone(),
                                        destination: path
                                            .parent()
                                            .unwrap_or(std::path::Path::new("."))
                                            .to_path_buf(),
                                        status: ExtractionStatus::Failed(e.to_string()),
                                        timestamp: time_now(),
                                        file_count: 0,
                                    });
                                }
                            }
                        }
                    }
                }
            }
        });

        self.watching = true;
        self.status_text = format!("Watching {}", self.downloads_dir.display());
    }

    fn stop_watching(&mut self) {
        self.watching = false;
        self.status_text = "Not watching".to_string();
    }
}

fn update(state: &mut Unzipper, message: Message) -> Task<Message> {
    match message {
        Message::ToggleWatch => {
            if state.watching {
                state.stop_watching();
            } else {
                state.start_watching();
            }
        }
        Message::Tick => {
            if let Ok(rx) = state.rx.lock() {
                while let Ok(result) = rx.try_recv() {
                    state.history.insert(0, result);
                    if state.history.len() > 100 {
                        state.history.truncate(100);
                    }
                }
            }
        }
        Message::Extracted(result) => {
            state.history.insert(0, result);
            if state.history.len() > 100 {
                state.history.truncate(100);
            }
        }
        Message::Clear => {
            state.history.clear();
        }
    }
    Task::none()
}

fn view(state: &Unzipper) -> Element<Message> {
    let header = row![
        text("Unzipper").size(24),
        Space::with_width(Length::Fill),
        iced::widget::toggler(state.watching)
            .on_toggle(|_| Message::ToggleWatch)
            .label("Auto-unzip"),
        button(text("Clear").size(14))
            .on_press(Message::Clear)
            .padding(8)
    ]
    .spacing(20)
    .align_y(Alignment::Center);

    let dir_info = text(format!("Watching: {}", state.downloads_dir.display()))
        .size(12)
        .color(Color::from_rgb(0.6, 0.6, 0.6));

    let status_row = row![dir_info, Space::with_width(Length::Fill), text(&state.status_text).size(12)]
        .spacing(10)
        .align_y(Alignment::Center);

    let history_list = if state.history.is_empty() {
        column![
            text("No extractions yet").size(14).color(Color::from_rgb(0.5, 0.5, 0.5)),
            text("Drop a .zip into your Downloads folder to auto-unzip")
                .size(12)
                .color(Color::from_rgb(0.5, 0.5, 0.5)),
        ]
        .spacing(8)
        .align_x(Alignment::Center)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    } else {
        let items: Vec<Element<Message>> = state
            .history
            .iter()
            .map(|r| extraction_item(r))
            .collect();
        column![
            text("Recent extractions").size(14),
            Space::with_height(Length::Fixed(8.0)),
            scrollable(column(items).spacing(6))
                .width(Length::Fill)
                .height(Length::Fill),
        ]
        .spacing(0)
        .into()
    };

    let content = column![
        header,
        Space::with_height(Length::Fixed(12.0)),
        status_row,
        Space::with_height(Length::Fixed(12.0)),
        history_list,
    ]
    .spacing(0)
    .max_width(700)
    .align_x(Alignment::Center);

    container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(24)
        .align_x(Horizontal::Center)
        .align_y(Vertical::Center)
        .into()
}

fn subscription(state: &Unzipper) -> Subscription<Message> {
    from_recipe(TickSubscription(state.rx.clone()))
        .map(|msg| msg)
}

struct TickSubscription(Arc<Mutex<mpsc::Receiver<ExtractionResult>>>);

impl Recipe for TickSubscription {
    type Output = Message;

    fn hash(&self, state: &mut Hasher) {
        StdHasher::write(state, b"TickSubscription");
    }

    fn stream(self: Box<Self>, _input: EventStream) -> BoxStream<'static, Self::Output> {
        let rx = self.0;
        Box::pin(stream::poll_fn(move |_cx| {
            if let Ok(rx) = rx.lock() {
                match rx.try_recv() {
                    Ok(result) => std::task::Poll::Ready(Some(Message::Extracted(result))),
                    Err(_) => std::task::Poll::Pending,
                }
            } else {
                std::task::Poll::Pending
            }
        }))
    }
}

fn extraction_item(result: &ExtractionResult) -> Element<Message> {
    let status_color = match result.status {
        ExtractionStatus::Completed => Color::from_rgb(0.2, 0.7, 0.3),
        ExtractionStatus::Started => Color::from_rgb(0.7, 0.7, 0.2),
        ExtractionStatus::Failed(_) => Color::from_rgb(0.8, 0.3, 0.3),
    };

    let status_text = match &result.status {
        ExtractionStatus::Completed => "Completed",
        ExtractionStatus::Started => "Extracting...",
        ExtractionStatus::Failed(e) => e.as_str(),
    };

    let archive_name = result
        .archive
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("archive");

    let dest_name = result
        .destination
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("destination");

    let item = column![
        row![
            text(archive_name).size(14),
            Space::with_width(Length::Fill),
            text(&result.timestamp).size(11).color(Color::from_rgb(0.5, 0.5, 0.5)),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
        row![
            text(format!("→ {}", dest_name)).size(12).color(Color::from_rgb(0.4, 0.4, 0.4)),
            Space::with_width(Length::Fill),
            text(status_text).size(11).color(status_color),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    ]
    .spacing(4)
    .padding(10)
    .width(Length::Fill);

    container(item)
        .style(|_theme: &Theme| iced::widget::container::Style {
            background: Some(iced::Background::Color(Color::from_rgb(0.05, 0.05, 0.07))),
            border: iced::border::Border {
                color: Color::from_rgb(0.15, 0.15, 0.2),
                width: 1.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        })
        .width(Length::Fill)
        .into()
}

fn time_now() -> String {
    use std::fmt::Write;
    let now = std::time::SystemTime::now();
    let datetime: chrono::DateTime<chrono::Local> = now.into();
    let mut s = String::new();
    let _ = write!(s, "{}", datetime.format("%H:%M:%S"));
    s
}

fn default_downloads_dir() -> Result<PathBuf, Box<dyn std::error::Error>> {
    match directories::BaseDirs::new() {
        Some(base) => Ok(base.home_dir().join("Downloads")),
        None => Ok(PathBuf::from(".")),
    }
}

fn main() -> iced::Result {
    iced::application("Unzipper", update, view)
        .subscription(subscription)
        .run_with(|| {
            let app = Unzipper::new().expect("failed to initialize unzipper");
            (app, Task::none())
        })
}
