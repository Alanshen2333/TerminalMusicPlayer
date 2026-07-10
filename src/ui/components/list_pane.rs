use crate::library::Track;
use crate::state::{AppState, Focus};
use crate::ui::theme::Theme;
use ratatui::{
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, ListState},
    Frame,
};

pub struct ListPane {
    pub title: String,
    pub focus: Focus,
}

impl ListPane {
    pub fn render(
        &self,
        frame: &mut Frame,
        area: Rect,
        state: &AppState,
    ) {
        let focused = state.focus == self.focus;
        let block = Block::default()
            .title(self.title.clone())
            .borders(Borders::ALL)
            .border_style(Theme::default().border_style(focused));

        let tracks: &[Track] = match self.focus {
            Focus::Library => &state.library,
            Focus::Queue => &state.queue.tracks,
            _ => &[],
        };

        let selected = match self.focus {
            Focus::Library => state.library_selected,
            Focus::Queue => state.queue_selected,
            _ => 0,
        };

        let items: Vec<ListItem> = tracks
            .iter()
            .enumerate()
            .map(|(i, track)| {
                let content = if track.duration.is_some() {
                    format!(
                        "{}. {} ({:02}:{:02})",
                        i + 1,
                        track.display_title(),
                        track.duration.unwrap().as_secs() / 60,
                        track.duration.unwrap().as_secs() % 60
                    )
                } else {
                    format!("{}. {}", i + 1, track.display_title())
                };
                let style = if i == selected && focused {
                    Theme::default().highlight_style()
                } else {
                    Style::default()
                };
                ListItem::new(Line::from(vec![Span::styled(content, style)]))
            })
            .collect();

        let list = List::new(items)
            .block(block)
            .highlight_style(Theme::default().highlight_style())
            .highlight_symbol("> ");

        let mut list_state = ListState::default();
        if !tracks.is_empty() {
            list_state.select(Some(selected));
        }

        frame.render_stateful_widget(list, area, &mut list_state);
    }
}
