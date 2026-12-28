mod extractor;

use iced::alignment::Alignment;
use iced::widget::{button, column, container, row, scrollable, text, Space};
use iced::{Color, Element, Length, Subscription, Task, Theme};

use extractor::{Extractor, ExtractionResult, ExtractionStatus};
use std::path::PathBuf;
use std::sync::mpsc;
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
    rx: mpsc::Receiver<ExtractionResult>,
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
            rx,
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

impl Default for Unzipper {
    fn default() -> Self {
        Self::new().expect("failed to initialize unzipper")
    }
}

impl iced::Application for Unzipper {
    type Executor = iced::executor::Default;
    type Message = Message;
    type Theme = Theme;
    type Flags = ();

    fn new(_flags: ()) -> (Self, Task<Message>) {
        let app = Self::new().expect("failed to initialize");
        (app, Task::none())
    }

    fn title(&self) -> String {
        String::from("Unzipper")
    }

    fn subscription(&self) -> Subscription<Message> {
        iced::Subscription::from_recipe(TickSubscription)
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::ToggleWatch => {
                if self.watching {
                    self.stop_watching();
                } else {
                    self.start_watching();
                }
            }
            Message::Tick => {
                while let Ok(result) = self.rx.try_recv() {
                    self.history.insert(0, result);
                    if self.history.len() > 100 {
                        self.history.truncate(100);
                    }
                }
            }
            Message::Clear => {
                self.history.clear();
            }
        }
        Task::none()
    }

    fn view(&self) -> Element<Message> {
        let header = row![
            text("Unzipper").size(24),
            Space::with_width(Length::Fill),
            iced::widget::toggler(self.watching, Message::ToggleWatch).label("Auto-unzip"),
            button(text("Clear").size(14))
                .on_press(Message::Clear)
                .padding(8)
        ]
        .spacing(20)
        .align_items(Alignment::Center);

        let dir_info = text(format!("Watching: {}", self.downloads_dir.display()))
            .size(12)
            .color(Color::from_rgb(0.6, 0.6, 0.6));

        let status_row = row![dir_info, Space::with_width(Length::Fill), text(&self.status_text).size(12)]
            .spacing(10)
            .align_items(Alignment::Center);

        let history_list = if self.history.is_empty() {
            column![
                text("No extractions yet").size(14).color(Color::from_rgb(0.5, 0.5, 0.5)),
                text("Drop a .zip into your Downloads folder to auto-unzip")
                    .size(12)
                    .color(Color::from_rgb(0.5, 0.5, 0.5)),
            ]
            .spacing(8)
            .align_items(Alignment::Center)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
        } else {
            let items: Vec<Element<Message>> = self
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
        .max_width(700);

        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(24)
            .center_x()
            .center_y()
            .into()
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
        .align_items(Alignment::Center),
        row![
            text(format!("→ {}", dest_name)).size(12).color(Color::from_rgb(0.4, 0.4, 0.4)),
            Space::with_width(Length::Fill),
            text(status_text).size(11).color(status_color),
        ]
        .spacing(10)
        .align_items(Alignment::Center),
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

struct TickSubscription;

impl iced::subscription::Recipe for TickSubscription {
    type Output = Message;

    fn hash(&self, state: &mut iced::Hasher) {
        use std::hash::Hasher;
        state.write(b"TickSubscription");
    }

    fn stream(
        self: Box<Self>,
        _input: iced::subscription::EventStream,
    ) -> iced::BoxStream<Self::Output> {
        use futures::stream;
        use std::time::Duration;

        Box::pin(stream::interval(Duration::from_millis(200)).map(|_| Message::Tick))
    }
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
    iced::application("Unzipper", Unzipper::update, Unzipper::view)
        .subscription(Unzipper::subscription)
        .run()
}
