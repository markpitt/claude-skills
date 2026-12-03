use crate::Skill;
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Wrap},
    Frame,
};
use std::collections::HashMap;

/// Represents the current UI state
#[derive(Debug, Clone)]
pub struct AppState {
    pub skills: Vec<Skill>,
    pub selected_index: usize,
    pub filter: Option<String>,
    /// True while the filter is being typed: letters go into the filter, not to the key bindings.
    pub filter_editing: bool,
    pub status_message: String,
    pub show_help: bool,
    pub scroll_position: u16,
    /// Kept between frames so the list scrolls to keep the selection in view.
    pub list_state: ListState,
}

impl AppState {
    pub fn new(skills: Vec<Skill>) -> Self {
        Self {
            skills,
            selected_index: 0,
            filter: None,
            filter_editing: false,
            status_message: "Ready".to_string(),
            show_help: false,
            scroll_position: 0,
            list_state: ListState::default().with_selected(Some(0)),
        }
    }

    /// Get the filtered list of skills. Matching ignores case and looks at the name, the
    /// description and the source feed.
    pub fn filtered_skills(&self) -> Vec<&Skill> {
        match self.filter.as_deref().map(str::to_lowercase) {
            Some(filter) if !filter.is_empty() => self
                .skills
                .iter()
                .filter(|skill| {
                    skill.name.to_lowercase().contains(&filter)
                        || skill.description.to_lowercase().contains(&filter)
                        || skill.source.to_lowercase().contains(&filter)
                })
                .collect(),
            _ => self.skills.iter().collect(),
        }
    }

    /// Start typing a filter, keeping any text already entered.
    pub fn start_filter(&mut self) {
        self.filter.get_or_insert_with(String::new);
        self.filter_editing = true;
    }

    /// Add a character to the filter being typed.
    pub fn push_filter_char(&mut self, c: char) {
        self.filter.get_or_insert_with(String::new).push(c);
        self.clamp_selection();
    }

    /// Remove the last character of the filter being typed.
    pub fn pop_filter_char(&mut self) {
        if let Some(filter) = &mut self.filter {
            filter.pop();
        }
        self.clamp_selection();
    }

    /// Stop typing and keep the filter.
    pub fn finish_filter(&mut self) {
        self.filter_editing = false;
        if self.filter.as_deref() == Some("") {
            self.filter = None;
        }
    }

    /// Drop the filter and show every skill.
    pub fn clear_filter(&mut self) {
        self.filter = None;
        self.filter_editing = false;
        self.selected_index = 0;
        self.clamp_selection();
    }

    /// Keep the selection inside the filtered list, and the list state in step with it.
    fn clamp_selection(&mut self) {
        let len = self.filtered_skills().len();
        if self.selected_index >= len {
            self.selected_index = len.saturating_sub(1);
        }
        self.list_state.select(if len == 0 {
            None
        } else {
            Some(self.selected_index)
        });
    }

    /// Get the currently selected skill
    pub fn selected_skill(&self) -> Option<&Skill> {
        let filtered = self.filtered_skills();
        if self.selected_index < filtered.len() {
            filtered.get(self.selected_index).copied()
        } else {
            None
        }
    }

    /// Move selection up
    pub fn move_up(&mut self) {
        if self.selected_index > 0 {
            self.selected_index -= 1;
            self.scroll_position = 0;
        }
        self.clamp_selection();
    }

    /// Move selection down
    pub fn move_down(&mut self) {
        let filtered_len = self.filtered_skills().len();
        if self.selected_index < filtered_len.saturating_sub(1) {
            self.selected_index += 1;
            self.scroll_position = 0;
        }
        self.clamp_selection();
    }

    /// Get language statistics for filtering
    pub fn get_language_stats(&self) -> HashMap<String, usize> {
        let mut stats: HashMap<String, usize> = HashMap::new();

        for skill in &self.skills {
            // Try to detect language from skill name or path
            let lang = detect_language(&skill.name, &skill.path);
            *stats.entry(lang).or_insert(0) += 1;
        }

        stats
    }
}

/// Detects programming language from skill metadata
fn detect_language(name: &str, _path: &std::path::Path) -> String {
    let name_lower = name.to_lowercase();

    if name_lower.contains("rust") || name_lower.contains("rs") {
        "Rust".to_string()
    } else if name_lower.contains("python") || name_lower.contains("py") {
        "Python".to_string()
    } else if name_lower.contains("typescript")
        || name_lower.contains("javascript")
        || name_lower.contains("ts")
        || name_lower.contains("js")
    {
        "TypeScript".to_string()
    } else if name_lower.contains("go") {
        "Go".to_string()
    } else if name_lower.contains("csharp") || name_lower.contains("dotnet") {
        "C#".to_string()
    } else {
        "Other".to_string()
    }
}

/// Renders the entire UI
pub fn render(f: &mut Frame, state: &mut AppState) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(3), Constraint::Length(3)].as_ref())
        .split(f.area());

    // Main content area (top)
    let main_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(30), Constraint::Percentage(70)].as_ref())
        .split(chunks[0]);

    // Left pane: Skill list
    render_skill_list(f, state, main_chunks[0]);

    // Right pane: Skill details
    render_skill_details(f, state, main_chunks[1]);

    // Bottom pane: Status/Help
    render_status_bar(f, state, chunks[1]);
}

/// Renders the left pane with the skill list
fn render_skill_list(f: &mut Frame, state: &mut AppState, area: Rect) {
    let filtered = state.filtered_skills();
    let items: Vec<ListItem> = filtered
        .iter()
        .enumerate()
        .map(|(idx, skill)| {
            let is_selected = idx == state.selected_index;
            let style = if is_selected {
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD)
                    .bg(Color::DarkGray)
            } else {
                Style::default().fg(Color::White)
            };

            let prefix = if is_selected { "► " } else { "  " };
            ListItem::new(Span::styled(format!("{}{}", prefix, skill.name), style))
        })
        .collect();

    let count = items.len();
    let title = match (&state.filter, state.filter_editing) {
        (Some(filter), true) => format!("Skills ({count}) filter: {filter}_"),
        (Some(filter), false) => format!("Skills ({count}) filter: {filter}"),
        (None, _) => format!("Skills ({count})"),
    };

    let list = List::new(items)
        .block(
            Block::default()
                .title(title)
                .borders(Borders::ALL)
                .border_type(ratatui::widgets::BorderType::Rounded),
        )
        .style(Style::default().fg(Color::White));

    // Stateful, so ratatui scrolls the list to keep the selected row on screen. A plain
    // render_widget drew from the top every frame, and the selection could run off the bottom.
    f.render_stateful_widget(list, area, &mut state.list_state);
}

/// Renders the right pane with skill details
fn render_skill_details(f: &mut Frame, state: &AppState, area: Rect) {
    if let Some(skill) = state.selected_skill() {
        let source_display = if skill.source.is_empty() {
            "local".to_string()
        } else {
            skill.source.clone()
        };

        let details = format!(
            "Name: {}\nVersion: {}\nSource: {}\nPath: {}\n\nDescription:\n{}",
            skill.name,
            skill.version.as_deref().unwrap_or("Unknown"),
            source_display,
            skill.path.display(),
            skill.description
        );

        let mut text = vec![];
        for line in details.lines() {
            text.push(Line::from(Span::raw(line)));
        }

        let paragraph = Paragraph::new(text)
            .block(
                Block::default()
                    .title("Details")
                    .borders(Borders::ALL)
                    .border_type(ratatui::widgets::BorderType::Rounded),
            )
            .style(Style::default().fg(Color::White))
            .alignment(Alignment::Left)
            .wrap(Wrap { trim: true });

        f.render_widget(paragraph, area);
    } else {
        let paragraph = Paragraph::new("No skills available")
            .block(
                Block::default()
                    .title("Details")
                    .borders(Borders::ALL)
                    .border_type(ratatui::widgets::BorderType::Rounded),
            )
            .style(Style::default().fg(Color::DarkGray));

        f.render_widget(paragraph, area);
    }
}

/// Renders the status/help bar at the bottom
fn render_status_bar(f: &mut Frame, state: &AppState, area: Rect) {
    let help_text = if state.filter_editing {
        "Type to filter | Enter: Keep | Esc: Clear"
    } else {
        "↑↓: Navigate | i: Install | d: Desktop zip | z: Zip | f or /: Filter | u: Update | q: Quit"
    };

    let status_line = Line::from(vec![
        Span::styled(&state.status_message, Style::default().fg(Color::Green)),
        Span::raw(" | "),
        Span::styled(help_text, Style::default().fg(Color::Cyan)),
    ]);

    let paragraph = Paragraph::new(status_line)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(ratatui::widgets::BorderType::Rounded),
        )
        .alignment(Alignment::Left)
        .style(Style::default().fg(Color::White).bg(Color::Black));

    f.render_widget(paragraph, area);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn skill(name: &str, description: &str) -> Skill {
        Skill {
            name: name.into(),
            description: description.into(),
            version: None,
            path: PathBuf::from(name),
            source: "local".into(),
        }
    }

    fn state() -> AppState {
        AppState::new(vec![
            skill("dotnet-guru", "Modern .NET"),
            skill("python-guru", "Python best practice"),
            skill("rust-guru", "Rust idioms"),
        ])
    }

    #[test]
    fn filter_is_typed_and_ignores_case() {
        let mut s = state();
        s.start_filter();
        for c in "PYTHON".chars() {
            s.push_filter_char(c);
        }
        let names: Vec<_> = s.filtered_skills().iter().map(|k| k.name.clone()).collect();
        assert_eq!(names, vec!["python-guru"]);
        s.finish_filter();
        assert!(!s.filter_editing);
        assert_eq!(s.selected_skill().unwrap().name, "python-guru");
    }

    #[test]
    fn selection_is_clamped_when_the_filter_narrows() {
        let mut s = state();
        s.move_down();
        s.move_down();
        assert_eq!(s.selected_index, 2);
        s.start_filter();
        s.push_filter_char('d');
        s.push_filter_char('o');
        assert_eq!(s.selected_index, 0);
        assert_eq!(s.list_state.selected(), Some(0));
        s.push_filter_char('z');
        assert!(s.selected_skill().is_none());
        assert_eq!(s.list_state.selected(), None);
        s.clear_filter();
        assert_eq!(s.filtered_skills().len(), 3);
    }

    #[test]
    fn list_state_follows_the_selection() {
        let mut s = state();
        s.move_down();
        assert_eq!(s.list_state.selected(), Some(1));
        s.move_up();
        assert_eq!(s.list_state.selected(), Some(0));
    }
}
