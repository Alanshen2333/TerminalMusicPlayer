use crate::library::Track;
use crate::state::{AppState, Focus, Mode};
use crate::ui::theme::Theme;
use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, ListState},
};

pub struct ListPane {
    pub title: String,
    pub focus: Focus,
}

impl ListPane {
    pub fn render(&self, frame: &mut Frame, area: Rect, state: &AppState) {
        let focused = state.focus == self.focus || state.mode == Mode::Search;

        let (items, selected, title): (Vec<ListItem<'static>>, usize, String) =
            if state.mode == Mode::Search {
                self.render_search(state, focused)
            } else {
                self.render_normal(state, focused)
            };

        let block = Block::default()
            .title(title)
            .borders(Borders::ALL)
            .border_style(Theme::default().border_style(focused));

        let list = List::new(items)
            .block(block)
            .highlight_style(Theme::default().highlight_style())
            .highlight_symbol("> ");

        let mut list_state = ListState::default();
        if selected < list.len() {
            list_state.select(Some(selected));
        }

        frame.render_stateful_widget(list, area, &mut list_state);
    }

    fn render_normal(
        &self,
        state: &AppState,
        focused: bool,
    ) -> (Vec<ListItem<'static>>, usize, String) {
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

        let items = tracks
            .iter()
            .enumerate()
            .map(|(i, track)| Self::item_for_track(i, track, i == selected && focused))
            .collect();

        (items, selected, self.title.clone())
    }

    fn render_search(
        &self,
        state: &AppState,
        focused: bool,
    ) -> (Vec<ListItem<'static>>, usize, String) {
        let total = match self.focus {
            Focus::Library => state.library.len(),
            Focus::Queue => state.queue.tracks.len(),
            _ => 0,
        };
        let title = format!("{} ({}/{})", self.title, state.search_results.len(), total);

        let items = state
            .search_results
            .iter()
            .enumerate()
            .map(|(i, &track_index)| {
                let track = match self.focus {
                    Focus::Library => state.library.get(track_index),
                    Focus::Queue => state.queue.tracks.get(track_index),
                    _ => None,
                };
                let selected = i == state.search_selected && focused;
                if let Some(track) = track {
                    Self::item_for_track(i, track, selected)
                } else {
                    ListItem::new(Line::from(vec![Span::styled(
                        format!("{}. ?", i + 1),
                        Style::default(),
                    )]))
                }
            })
            .collect();

        (items, state.search_selected, title)
    }

    fn item_for_track(i: usize, track: &Track, selected: bool) -> ListItem<'static> {
        let content = if let Some(duration) = track.duration {
            format!(
                "{}. {} ({:02}:{:02})",
                i + 1,
                track.display_title(),
                duration.as_secs() / 60,
                duration.as_secs() % 60
            )
        } else {
            format!("{}. {}", i + 1, track.display_title())
        };
        let style = if selected {
            Theme::default().highlight_style()
        } else {
            Style::default()
        };
        ListItem::new(Line::from(vec![Span::styled(content, style)]))
    }
}
