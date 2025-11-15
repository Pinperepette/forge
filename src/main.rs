use anyhow::{Context, Result};
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Wrap},
    Frame, Terminal,
};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Command {
    pub name: String,
    pub description: String,
    pub command: String,
    #[serde(default)]
    pub params: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Category {
    pub name: String,
    pub description: String,
    pub commands: Vec<Command>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Config {
    pub categories: Vec<Category>,
}

impl Config {
    pub fn load(path: &str) -> Result<Self> {
        let content = fs::read_to_string(path)
            .with_context(|| format!("Failed to read config file: {}", path))?;

        let config: Config = serde_yaml::from_str(&content)
            .with_context(|| "Failed to parse YAML config")?;

        Ok(config)
    }

    pub fn default_path() -> PathBuf {
        // Try multiple locations
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());

        // 1. Try ~/.config/forge/commands.yaml
        let config_path = PathBuf::from(&home).join(".config/forge/commands.yaml");
        if config_path.exists() {
            return config_path;
        }

        // 2. Try current directory
        let local_path = PathBuf::from("commands.yaml");
        if local_path.exists() {
            return local_path;
        }

        // 3. Default to config directory (will be created on first run)
        config_path
    }
}

enum Focus {
    Categories,
    Commands,
}

struct App {
    config: Config,
    category_state: ListState,
    command_state: ListState,
    focus: Focus,
    should_quit: bool,
}

impl App {
    fn new(config: Config) -> Self {
        let mut category_state = ListState::default();
        if !config.categories.is_empty() {
            category_state.select(Some(0));
        }

        Self {
            config,
            category_state,
            command_state: ListState::default(),
            focus: Focus::Categories,
            should_quit: false,
        }
    }

    fn selected_category(&self) -> Option<&Category> {
        self.category_state
            .selected()
            .and_then(|i| self.config.categories.get(i))
    }

    fn selected_command(&self) -> Option<&Command> {
        self.command_state
            .selected()
            .and_then(|i| self.selected_category()?.commands.get(i))
    }

    fn next_category(&mut self) {
        let i = match self.category_state.selected() {
            Some(i) => {
                if i >= self.config.categories.len() - 1 {
                    0
                } else {
                    i + 1
                }
            }
            None => 0,
        };
        self.category_state.select(Some(i));
        self.command_state.select(None);
    }

    fn previous_category(&mut self) {
        let i = match self.category_state.selected() {
            Some(i) => {
                if i == 0 {
                    self.config.categories.len() - 1
                } else {
                    i - 1
                }
            }
            None => 0,
        };
        self.category_state.select(Some(i));
        self.command_state.select(None);
    }

    fn next_command(&mut self) {
        if let Some(category) = self.selected_category() {
            if category.commands.is_empty() {
                return;
            }

            let i = match self.command_state.selected() {
                Some(i) => {
                    if i >= category.commands.len() - 1 {
                        0
                    } else {
                        i + 1
                    }
                }
                None => 0,
            };
            self.command_state.select(Some(i));
        }
    }

    fn previous_command(&mut self) {
        if let Some(category) = self.selected_category() {
            if category.commands.is_empty() {
                return;
            }

            let i = match self.command_state.selected() {
                Some(i) => {
                    if i == 0 {
                        category.commands.len() - 1
                    } else {
                        i - 1
                    }
                }
                None => 0,
            };
            self.command_state.select(Some(i));
        }
    }

    fn switch_focus(&mut self) {
        self.focus = match self.focus {
            Focus::Categories => {
                if let Some(category) = self.selected_category() {
                    if !category.commands.is_empty() {
                        if self.command_state.selected().is_none() {
                            self.command_state.select(Some(0));
                        }
                        Focus::Commands
                    } else {
                        Focus::Categories
                    }
                } else {
                    Focus::Categories
                }
            }
            Focus::Commands => Focus::Categories,
        };
    }
}

fn run_app<B: ratatui::backend::Backend>(
    terminal: &mut Terminal<B>,
    mut app: App,
) -> Result<Option<Command>> {
    loop {
        terminal.draw(|f| ui(f, &mut app))?;

        if let Event::Key(key) = event::read()? {
            if key.kind == KeyEventKind::Press {
                match key.code {
                    KeyCode::Char('q') | KeyCode::Esc => {
                        app.should_quit = true;
                        return Ok(None);
                    }
                    KeyCode::Tab | KeyCode::Left | KeyCode::Right => {
                        app.switch_focus();
                    }
                    KeyCode::Down => match app.focus {
                        Focus::Categories => app.next_category(),
                        Focus::Commands => app.next_command(),
                    },
                    KeyCode::Up => match app.focus {
                        Focus::Categories => app.previous_category(),
                        Focus::Commands => app.previous_command(),
                    },
                    KeyCode::Enter => {
                        if let Some(cmd) = app.selected_command() {
                            return Ok(Some(cmd.clone()));
                        }
                    }
                    _ => {}
                }
            }
        }

        if app.should_quit {
            break;
        }
    }

    Ok(None)
}

fn prompt_for_params(params: &[String]) -> Result<Vec<(String, String)>> {
    use std::io::{self, Write};

    let mut values = Vec::new();

    for param in params {
        print!("Enter value for {}: ", param);
        io::stdout().flush()?;

        let mut input = String::new();
        io::stdin().read_line(&mut input)?;
        let value = input.trim().to_string();

        values.push((param.clone(), value));
    }

    Ok(values)
}

fn substitute_params(command: &str, params: &[(String, String)]) -> String {
    let mut result = command.to_string();

    for (param, value) in params {
        let placeholder = format!("{{{}}}", param);
        result = result.replace(&placeholder, value);
    }

    result
}

fn ui(f: &mut Frame, app: &mut App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(0),
            Constraint::Length(5),
        ])
        .split(f.area());

    // Help bar
    let help_text = vec![
        Line::from(vec![
            Span::styled("↑/↓", Style::default().fg(Color::Magenta).add_modifier(Modifier::BOLD)),
            Span::raw(" Navigate  "),
            Span::styled("Tab/←/→", Style::default().fg(Color::Magenta).add_modifier(Modifier::BOLD)),
            Span::raw(" Switch  "),
            Span::styled("Enter", Style::default().fg(Color::Magenta).add_modifier(Modifier::BOLD)),
            Span::raw(" Execute  "),
            Span::styled("q/Esc", Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)),
            Span::raw(" Quit"),
        ]),
    ];
    let help = Paragraph::new(help_text)
        .block(Block::default().borders(Borders::ALL).title("Forge - Interactive Command Cheatsheet"));
    f.render_widget(help, chunks[0]);

    // Main content
    let main_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(chunks[1]);

    // Categories list
    let categories: Vec<ListItem> = app
        .config
        .categories
        .iter()
        .map(|cat| {
            let content = vec![Line::from(vec![
                Span::styled(&cat.name, Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
                Span::raw(" "),
                Span::styled(&cat.description, Style::default().fg(Color::Gray)),
            ])];
            ListItem::new(content)
        })
        .collect();

    let categories_title = match app.focus {
        Focus::Categories => "Categories [ACTIVE]",
        Focus::Commands => "Categories",
    };

    let categories_style = match app.focus {
        Focus::Categories => Style::default().fg(Color::Magenta),
        Focus::Commands => Style::default(),
    };

    let categories_list = List::new(categories)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(categories_title)
                .border_style(categories_style),
        )
        .highlight_style(
            Style::default()
                .bg(Color::Magenta)
                .fg(Color::Black)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("▶ ");

    f.render_stateful_widget(categories_list, main_chunks[0], &mut app.category_state);

    // Commands list
    let current_category = app.category_state.selected()
        .and_then(|i| app.config.categories.get(i))
        .cloned();

    if let Some(category) = current_category {
        let commands: Vec<ListItem> = category
            .commands
            .iter()
            .map(|cmd| {
                let content = vec![Line::from(vec![
                    Span::styled(&cmd.name, Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
                    Span::raw(" - "),
                    Span::styled(&cmd.description, Style::default().fg(Color::Gray)),
                ])];
                ListItem::new(content)
            })
            .collect();

        let commands_title = match app.focus {
            Focus::Commands => "Commands [ACTIVE]",
            Focus::Categories => "Commands",
        };

        let commands_style = match app.focus {
            Focus::Commands => Style::default().fg(Color::Magenta),
            Focus::Categories => Style::default(),
        };

        let commands_list = List::new(commands)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title(commands_title)
                    .border_style(commands_style),
            )
            .highlight_style(
                Style::default()
                    .bg(Color::Magenta)
                    .fg(Color::Black)
                    .add_modifier(Modifier::BOLD),
            )
            .highlight_symbol("▶ ");

        f.render_stateful_widget(commands_list, main_chunks[1], &mut app.command_state);
    }

    // Command details
    if let Some(cmd) = app.selected_command() {
        let mut details = vec![
            Line::from(vec![
                Span::styled("Command: ", Style::default().add_modifier(Modifier::BOLD)),
                Span::styled(&cmd.command, Style::default().fg(Color::Magenta).add_modifier(Modifier::BOLD)),
            ]),
        ];

        if !cmd.params.is_empty() {
            details.push(Line::from(vec![
                Span::styled("Parameters: ", Style::default().add_modifier(Modifier::BOLD)),
                Span::raw(cmd.params.join(", ")),
            ]));
        }

        let details_para = Paragraph::new(details)
            .block(Block::default().borders(Borders::ALL).title("Details"))
            .wrap(Wrap { trim: true });

        f.render_widget(details_para, chunks[2]);
    } else {
        let empty = Paragraph::new("Select a command to see details")
            .block(Block::default().borders(Borders::ALL).title("Details"))
            .style(Style::default().fg(Color::Gray));
        f.render_widget(empty, chunks[2]);
    }
}

fn main() -> Result<()> {
    // Load configuration
    let config_path = Config::default_path();
    let config = Config::load(config_path.to_str().unwrap())?;

    // Setup terminal
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    // Create app and run
    let app = App::new(config);
    let selected_command = run_app(&mut terminal, app);

    // Restore terminal
    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    // Process selected command
    match selected_command {
        Ok(Some(cmd)) => {
            let final_command = if cmd.params.is_empty() {
                cmd.command.clone()
            } else {
                println!("\n{} requires parameters:\n", cmd.name);
                let param_values = prompt_for_params(&cmd.params)?;
                substitute_params(&cmd.command, &param_values)
            };

            println!("\n$ {}\n", final_command);

            // Execute the command
            use std::process::Command;

            let status = if cfg!(target_os = "windows") {
                Command::new("cmd")
                    .arg("/C")
                    .arg(&final_command)
                    .status()
            } else {
                Command::new("sh")
                    .arg("-c")
                    .arg(&final_command)
                    .status()
            };

            match status {
                Ok(exit_status) => {
                    if !exit_status.success() {
                        eprintln!("\nCommand exited with status: {}", exit_status);
                    }
                }
                Err(e) => {
                    eprintln!("\nFailed to execute command: {}", e);
                }
            }
        }
        Ok(None) => {
            // User quit without selecting
        }
        Err(err) => {
            eprintln!("Error: {:?}", err);
        }
    }

    Ok(())
}
